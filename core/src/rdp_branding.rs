//! Apply the application icon to the native FreeRDP X11/XWayland window.
//! Only windows owned by our specific child PID and FreeRDP class are changed.
use std::{collections::HashSet, io::Cursor, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::Duration};
use x11rb::{connection::Connection, protocol::xproto::{Atom, AtomEnum, ConnectionExt, PropMode, Window}, rust_connection::RustConnection, wrapper::ConnectionExt as _};

pub(crate) const DEFAULT_CLASS: &str = "origamishell";
const ICONS: &[&[u8]] = &[include_bytes!("../../src-tauri/icons/32x32.png"), include_bytes!("../../src-tauri/icons/128x128.png")];

fn icon_data() -> Option<Vec<u32>> {
    let mut icon = Vec::new();
    for bytes in ICONS {
        let mut reader = png::Decoder::new(Cursor::new(*bytes)).read_info().ok()?;
        let size = reader.output_buffer_size()?;
        if size > 512 * 512 * 4 { return None; }
        let mut buf = vec![0; size];
        let info = reader.next_frame(&mut buf).ok()?;
        if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight { return None; }
        icon.extend([info.width, info.height]);
        for p in buf[..info.buffer_size()].chunks_exact(4) {
            icon.push(u32::from_be_bytes([p[3],p[0],p[1],p[2]]));
        }
    }
    Some(icon)
}
fn class_parts(value: &[u8]) -> Option<(&str,&str)> {
    let mut parts = value.split(|b| *b == 0);
    Some((std::str::from_utf8(parts.next()?).ok()?,std::str::from_utf8(parts.next()?).ok()?))
}
fn safe_class(class: &str) -> bool {
    !class.is_empty() && class.len() <= 100 && class.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

struct Display {
    conn: RustConnection,
    clients: Atom,
    pid: Atom,
    icon: Atom,
}
impl Display {
    fn open() -> Option<Self> {
        let (conn, _) = x11rb::connect(None).ok()?;
        let atom = |name: &[u8]| conn.intern_atom(false,name).ok()?.reply().ok().map(|r| r.atom);
        let (clients,pid,icon) = (atom(b"_NET_CLIENT_LIST")?,atom(b"_NET_WM_PID")?,atom(b"_NET_WM_ICON")?);
        Some(Self { conn, clients, pid, icon })
    }
    fn windows(&self) -> Vec<Window> {
        let mut out = Vec::new();
        for screen in &self.conn.setup().roots {
            let root = screen.root;
            if let Some(list) = self.conn.get_property(false,root,self.clients,AtomEnum::WINDOW,0,8192).ok()
                .and_then(|r| r.reply().ok()).and_then(|r| r.value32().map(|v| v.collect::<Vec<_>>())) {
                out.extend(list);
            } else if let Some(tree) = self.conn.query_tree(root).ok().and_then(|r| r.reply().ok()) {
                out.extend(tree.children.into_iter().take(8192));
            }
        }
        out
    }
    fn pid(&self,window: Window) -> Option<u32> {
        self.conn.get_property(false,window,self.pid,AtomEnum::CARDINAL,0,1).ok()?.reply().ok()?.value32()?.next()
    }
    fn class(&self,window: Window) -> Option<Vec<u8>> {
        let r = self.conn.get_property(false,window,AtomEnum::WM_CLASS,AtomEnum::STRING,0,64).ok()?.reply().ok()?;
        if r.format != 8 { return None; }
        Some(r.value)
    }
    fn own_class(&self) -> Option<String> {
        self.windows().into_iter().find_map(|w| {
            if self.pid(w) != Some(std::process::id()) { return None; }
            let raw = self.class(w)?;
            let (_,class) = class_parts(&raw)?;
            safe_class(class).then(||class.to_string())
        })
    }
    fn set_icon(&self,window: Window,icon: &[u32]) -> bool {
        self.conn.change_property32(PropMode::REPLACE,window,self.icon,AtomEnum::CARDINAL,icon)
            .ok().is_some_and(|r| r.check().is_ok())
    }
}
/// Use the actual main window class under X11, otherwise the bundled binary's name.
pub(crate) fn application_class() -> String {
    Display::open().and_then(|d| d.own_class()).unwrap_or_else(|| DEFAULT_CLASS.into())
}
fn owned_freerdp(class: &[u8],expected: &str) -> bool {
    class_parts(class).is_some_and(|(name,group)| matches!(name,"xfreerdp"|"xfreerdp3") && group==expected)
}
/// Best-effort background integration: never blocks or fails the actual RDP connection.
pub(crate) fn watch(pid: u32,class: String,stop: Arc<AtomicBool>) {
    thread::spawn(move || {
        let Some(display) = Display::open() else { return };
        let Some(icon) = icon_data() else { return };
        let mut branded = HashSet::new();
        while !stop.load(Ordering::Acquire) {
            let windows = display.windows();
            branded.retain(|w|windows.contains(w));
            for window in windows {
                if branded.contains(&window) || display.pid(window)!=Some(pid) { continue; }
                if !display.class(window).is_some_and(|raw|owned_freerdp(&raw,&class)) { continue; }
                if display.set_icon(window,&icon) { branded.insert(window); }
            }
            // Scan rapidly until FreeRDP opens its window, then less often for recreated windows.
            let delay = if branded.is_empty() { 250 } else { 1500 };
            thread::sleep(Duration::from_millis(delay));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_logo_is_valid_ewmh_argb() {
        let data=icon_data().unwrap();
        assert_eq!(&data[0..2], &[32,32]);
        let second=2+32*32;
        assert_eq!(&data[second..second+2], &[128,128]);
        assert_eq!(data.len(),second+2+128*128);
        assert!(data[2..second].iter().any(|pixel|pixel>>24>0));
        assert_eq!(u32::from_be_bytes([0x99,0x12,0x34,0x56]),0x99123456);
    }
    #[test]
    fn freerdp_class_filter_is_specific() {
        assert!(owned_freerdp(b"xfreerdp\0origamishell\0","origamishell"));
        assert!(!owned_freerdp(b"firefox\0origamishell\0","origamishell"));
        assert!(!owned_freerdp(b"xfreerdp\0OtherApp\0","origamishell"));
        assert!(!safe_class("bad class"));
    }
}
