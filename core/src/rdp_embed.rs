//! X11-only experimental native viewport. No window belonging to another process is adopted.
use serde::Deserialize;
use x11rb::{connection::Connection,protocol::xproto::{AtomEnum,ConnectionExt,ConfigureWindowAux,CreateWindowAux,StackMode,Window,WindowClass},rust_connection::RustConnection};
use crate::{err,Result};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct Viewport {pub x:i32,pub y:i32,pub width:u16,pub height:u16,pub visible:bool}
impl Viewport {
    fn valid(self)->bool{self.x>=0&&self.y>=0&&self.x<=32767&&self.y<=32767&&self.width>0&&self.height>0&&self.width<=8192&&self.height<=8192}
}
pub(crate) struct Embedded {conn:RustConnection,window:Window,parent:Window,shown:bool,last:Option<Viewport>}
fn main_window(conn:&RustConnection)->Option<Window>{
    let atom=|name:&[u8]|conn.intern_atom(false,name).ok()?.reply().ok().map(|r|r.atom);
    let list=atom(b"_NET_CLIENT_LIST")?;let pid=atom(b"_NET_WM_PID")?;let title=atom(b"_NET_WM_NAME")?;
    for screen in &conn.setup().roots {
        let reply=conn.get_property(false,screen.root,list,AtomEnum::WINDOW,0,8192).ok()?.reply().ok()?;
        let Some(windows)=reply.value32() else{continue};
        for w in windows {
            let ours=conn.get_property(false,w,pid,AtomEnum::CARDINAL,0,1).ok().and_then(|r|r.reply().ok()).and_then(|r|r.value32().and_then(|mut v|v.next()))==Some(std::process::id());
            if !ours{continue;}
            let name=conn.get_property(false,w,title,AtomEnum::ANY,0,128).ok().and_then(|r|r.reply().ok()).map(|r|r.value);
            if name.as_deref()==Some(b"OrigamiShell"){return Some(w);}
        }
    }
    None
}
impl Embedded {
    pub fn new(rect:Viewport)->Result<Self>{
        if !rect.valid(){return Err("Zone RDP intégrée invalide".into())}
        let (conn,_)=x11rb::connect(None).map_err(|_|"Le mode intégré nécessite une fenêtre OrigamiShell X11/XWayland ; ouvrez en fenêtre séparée.")?;
        let parent=main_window(&conn).ok_or("Mode intégré indisponible sur cette session Wayland native. Utilisez la fenêtre séparée (ou démarrez OrigamiShell sous XWayland).")?;
        let window=conn.generate_id().map_err(err)?;
        conn.create_window(x11rb::COPY_DEPTH_FROM_PARENT,window,parent,rect.x as i16,rect.y as i16,rect.width,rect.height,0,WindowClass::INPUT_OUTPUT,x11rb::COPY_FROM_PARENT,&CreateWindowAux::new().background_pixel(0)).map_err(err)?.check().map_err(err)?;
        let mut this=Self{conn,window,parent,shown:false,last:None};
        // Initial mapping is performed only after the backend has accepted this viewport.
        this.update(rect,None)?;
        Ok(this)
    }
    pub fn id(&self)->Window{self.window}
    pub fn update(&mut self,mut rect:Viewport,child_pid:Option<u32>)->Result<()> {
        if !rect.valid(){return Err("Zone RDP intégrée invalide".into());}
        let geom=self.conn.get_geometry(self.parent).map_err(err)?.reply().map_err(err)?;
        if rect.x>=i32::from(geom.width)||rect.y>=i32::from(geom.height){rect.visible=false;}
        if rect.visible{
            rect.width=rect.width.min((i32::from(geom.width)-rect.x) as u16);
            rect.height=rect.height.min((i32::from(geom.height)-rect.y) as u16);
        }
        let changed=self.last!=Some(rect);
        if rect.visible {
            if changed {self.conn.configure_window(self.window,&ConfigureWindowAux::new().x(rect.x).y(rect.y).width(u32::from(rect.width)).height(u32::from(rect.height)).stack_mode(StackMode::ABOVE)).map_err(err)?.check().map_err(err)?;}
            if !self.shown {self.conn.map_window(self.window).map_err(err)?.check().map_err(err)?;self.shown=true;}
            // FreeRDP creates its own child asynchronously. Resize only that exact process.
            if let Some(pid)=child_pid{
                let atom=self.conn.intern_atom(false,b"_NET_WM_PID").map_err(err)?.reply().map_err(err)?.atom;
                for child in self.conn.query_tree(self.window).map_err(err)?.reply().map_err(err)?.children{
                    let owned=self.conn.get_property(false,child,atom,AtomEnum::CARDINAL,0,1).ok().and_then(|r|r.reply().ok()).and_then(|r|r.value32().and_then(|mut v|v.next()))==Some(pid);
                    if !owned{continue;}
                    if let Ok(cookie)=self.conn.get_geometry(child){if let Ok(g)=cookie.reply(){
                        if g.width!=rect.width||g.height!=rect.height||g.x!=0||g.y!=0{let _=self.conn.configure_window(child,&ConfigureWindowAux::new().x(0).y(0).width(u32::from(rect.width)).height(u32::from(rect.height))).and_then(|r|{let _=r.check();Ok(())});}
                    }}
                }
            }
        }else if self.shown{self.conn.unmap_window(self.window).map_err(err)?.check().map_err(err)?;self.shown=false;}
        self.last=Some(rect);
        self.conn.flush().map_err(err)
    }
}
impl Drop for Embedded{fn drop(&mut self){let _=self.conn.destroy_window(self.window);let _=self.conn.flush();}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn viewport_bounds(){let v=Viewport{x:10,y:15,width:800,height:600,visible:true};assert!(v.valid());assert!(!Viewport{width:0,..v}.valid());assert!(!Viewport{x:-1,..v}.valid());}
}
