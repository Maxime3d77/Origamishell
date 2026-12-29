//! Keep mstsc a native top-level window, owned by the application's frame.
//! Only the TigerVNC viewer still uses cross-process child parenting.
use crate::{err,Result};
use serde::Deserialize;
use std::ptr::null_mut;
use windows_sys::core::BOOL;
use windows_sys::Win32::{Foundation::{HWND,LPARAM,POINT,RECT,GetLastError,SetLastError},Graphics::Gdi::ClientToScreen,
    UI::WindowsAndMessaging::*};

#[derive(Clone,Copy,Debug,Deserialize,PartialEq,Eq)]
pub struct Viewport {pub x:i32,pub y:i32,pub width:u16,pub height:u16,pub visible:bool}
impl Viewport{
    pub(crate) fn valid(self)->bool{self.x>=0&&self.y>=0&&self.x<=32767&&self.y<=32767&&self.width>0&&self.height>0&&self.width<=8192&&self.height<=8192}
    fn clip(mut self,bounds:RECT,minimized:bool)->Self{
        let width=(bounds.right-bounds.left-self.x).max(0);
        let height=(bounds.bottom-bounds.top-self.y).max(0);
        if width==0||height==0||minimized{self.visible=false;}
        if self.visible{self.width=self.width.min(width.min(8192) as u16);self.height=self.height.min(height.min(8192) as u16);}
        self
    }
}
fn owns(hwnd:HWND,pid:u32)->bool{
    let mut actual=0;
    !hwnd.is_null()&&unsafe{IsWindow(hwnd)!=0&&GetWindowThreadProcessId(hwnd,&mut actual)!=0&&actual==pid}
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Viewer{Rdp,Vnc}
fn main_class(hwnd:HWND)->String{
    let mut class=[0u16;128];
    let len=unsafe{GetClassNameW(hwnd,class.as_mut_ptr(),class.len() as i32)};
    if len>0{String::from_utf16_lossy(&class[..len as usize])}else{String::new()}
}
fn viewer_match(viewer:Viewer,class:&str,title:&str)->bool{
    match viewer{
        Viewer::Rdp=>class.eq_ignore_ascii_case("TscShellContainerClass"),
        Viewer::Vnc=> (class.eq_ignore_ascii_case("vncviewer")||class.eq_ignore_ascii_case("FLTK"))&&crate::vnc::desktop_window_title(title),
    }
}
fn window_matches(hwnd:HWND,viewer:Viewer)->bool{
    let class=main_class(hwnd);
    if viewer==Viewer::Rdp{return viewer_match(viewer,&class,"")}
    let mut title=[0u16;2048];
    let n=unsafe{GetWindowTextW(hwnd,title.as_mut_ptr(),title.len() as i32)};
    n>0&&viewer_match(viewer,&class,&String::from_utf16_lossy(&title[..n as usize]))
}
struct Search{pid:u32,found:HWND,viewer:Viewer}
// mstsc can create its container before it finishes prompting the user.
// Leave modal security and credential dialogs in control of their owner.
fn ready_for_embedding(hwnd:HWND,viewer:Viewer)->bool{
    viewer!=Viewer::Rdp || unsafe { GetWindowLongPtrW(hwnd,GWL_STYLE) & WS_DISABLED as isize == 0 }
}
unsafe extern "system" fn enumerate(hwnd:HWND,p:LPARAM)->BOOL{
    let search=unsafe{&mut *(p as *mut Search)};
    if owns(hwnd,search.pid)&&window_matches(hwnd,search.viewer)&&ready_for_embedding(hwnd,search.viewer)&&unsafe{IsWindowVisible(hwnd)!=0&&GetWindow(hwnd,GW_OWNER).is_null()}{
        search.found=hwnd;0
    }else{1}
}
fn find_viewer(pid:u32,viewer:Viewer)->HWND{
    let mut search=Search{pid,found:null_mut(),viewer};
    unsafe{EnumWindows(Some(enumerate),(&mut search as *mut Search) as LPARAM)};
    search.found
}
fn set_long(hwnd:HWND,index:i32,value:isize)->Result<isize>{
    unsafe{SetLastError(0);let old=SetWindowLongPtrW(hwnd,index,value);
        if old==0&&GetLastError()!=0{return Err(format!("Modification de fenêtre distante refusée : {}",std::io::Error::last_os_error()))}
        Ok(old)
    }
}
fn attach_owned(child:HWND,parent:HWND,pid:u32)->Result<()> {
    // Revalidate both handles immediately before mutation; HWNDs may be recycled.
    if !owns(parent,std::process::id())||!owns(child,pid)||child==parent {
        return Err("Fenêtre distante ou parent invalide.".into())
    }
    unsafe{
        let style=GetWindowLongPtrW(child,GWL_STYLE);
        let exstyle=GetWindowLongPtrW(child,GWL_EXSTYLE);
        let remove=(WS_POPUP|WS_CAPTION|WS_THICKFRAME|WS_SYSMENU|WS_MINIMIZEBOX|WS_MAXIMIZEBOX) as isize;
        let new_style=(style&!remove)|(WS_CHILD|WS_CLIPSIBLINGS) as isize;
        let new_ex=exstyle&!((WS_EX_APPWINDOW|WS_EX_TOPMOST|WS_EX_WINDOWEDGE|WS_EX_CLIENTEDGE) as isize);
        set_long(child,GWL_STYLE,new_style)?;
        if let Err(e)=set_long(child,GWL_EXSTYLE,new_ex){let _=set_long(child,GWL_STYLE,style);return Err(e)}
        SetLastError(0);
        let result=SetParent(child,parent);
        if (result.is_null()&&GetLastError()!=0)||GetParent(child)!=parent {
            let code=std::io::Error::last_os_error();
            let _=set_long(child,GWL_STYLE,style);let _=set_long(child,GWL_EXSTYLE,exstyle);
            return Err(format!("Windows refuse l’intégration de cette fenêtre distante : {code}. Utilisez le mode séparé."))
        }
        // Recompute non-client dimensions after removing the frame.
        if SetWindowPos(child,HWND_TOP,0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_FRAMECHANGED|SWP_ASYNCWINDOWPOS)==0{
            return Err(format!("Impossible d’adapter la fenêtre distante : {}",std::io::Error::last_os_error()))
        }
    }
    Ok(())
}
// Converting mstsc to a child with SetParent can move the desktop behind
// the WebView, reset DPI handling, or break the client's own window logic.
// Keep it above its owner only. Never mark it topmost or take input focus.
struct NativeFrame {
    hwnd:HWND,
    style:isize,
    ex_style:isize,
    bounds:RECT,
}
pub(crate) struct RdpDesktop {
    parent:HWND,
    pid:u32,
    frame:Option<NativeFrame>,
    candidate:HWND,
    last:Option<Viewport>,
    visible_confirmed:bool,
    misses:u8,
}
impl RdpDesktop {
    pub(crate) fn new(parent:usize,pid:u32)->Result<Self>{
        let parent=parent as HWND;
        if !owns(parent,std::process::id()){return Err("Fenêtre principale Windows introuvable.".into())}
        Ok(Self{parent,pid,frame:None,candidate:null_mut(),last:None,visible_confirmed:false,misses:0})
    }
    pub(crate) fn attached(&self)->bool{self.visible_confirmed}
    fn matches(&self,hwnd:HWND)->bool{
        owns(hwnd,self.pid)&&window_matches(hwnd,Viewer::Rdp)
            && unsafe{GetWindowLongPtrW(hwnd,GWL_STYLE)&WS_CHILD as isize==0}
    }
    fn attach(&mut self,hwnd:HWND)->Result<()> {
        if !self.matches(hwnd)||!ready_for_embedding(hwnd,Viewer::Rdp)
            ||unsafe{!GetWindow(hwnd,GW_OWNER).is_null()||IsWindowVisible(hwnd)==0}{
            return Err("La fenêtre RDP a changé pendant la connexion.".into());
        }
        unsafe{
            let mut bounds=RECT::default();
            if GetWindowRect(hwnd,&mut bounds)==0{return Err(err(std::io::Error::last_os_error()))}
            let style=GetWindowLongPtrW(hwnd,GWL_STYLE);
            let ex_style=GetWindowLongPtrW(hwnd,GWL_EXSTYLE);
            if ex_style & WS_EX_TOPMOST as isize != 0 {
                return Err("Le client RDP est en mode toujours visible.".into());
            }
            // Save everything before mutation. Drop rolls back even partial changes.
            self.frame=Some(NativeFrame{hwnd,style,ex_style,bounds});
            set_long(hwnd,GWLP_HWNDPARENT,self.parent as isize)?;
            if GetWindow(hwnd,GW_OWNER)!=self.parent{return Err("Windows a refusé le rattachement du bureau.".into())}
            let remove=(WS_CAPTION|WS_THICKFRAME|WS_SYSMENU|WS_MINIMIZEBOX|WS_MAXIMIZEBOX|WS_MAXIMIZE) as isize;
            set_long(hwnd,GWL_STYLE,(style & !remove)|WS_POPUP as isize)?;
            set_long(hwnd,GWL_EXSTYLE,ex_style & !((WS_EX_APPWINDOW|WS_EX_WINDOWEDGE|WS_EX_CLIENTEDGE) as isize))?;
        }
        Ok(())
    }
    fn release(&mut self){
        let Some(frame)=self.frame.take() else{return};
        if !self.matches(frame.hwnd){return}
        unsafe{
            let owner=GetWindow(frame.hwnd,GW_OWNER);
            if !owner.is_null()&&owner!=self.parent{return}
            if owner==self.parent{let _=set_long(frame.hwnd,GWLP_HWNDPARENT,0);}
            let _=set_long(frame.hwnd,GWL_STYLE,frame.style);
            let _=set_long(frame.hwnd,GWL_EXSTYLE,frame.ex_style);
            let r=frame.bounds;
            SetWindowPos(frame.hwnd,null_mut(),r.left,r.top,r.right-r.left,r.bottom-r.top,
                SWP_NOZORDER|SWP_NOACTIVATE|SWP_FRAMECHANGED|SWP_ASYNCWINDOWPOS|SWP_SHOWWINDOW);
        }
    }
    pub(crate) fn update(&mut self,rect:Viewport)->Result<bool>{
        if !rect.valid(){return Err("Zone RDP intégrée invalide.".into())}
        if !owns(self.parent,std::process::id()){return Err("Fenêtre principale fermée.".into())}
        if let Some(frame)=&self.frame{
            if !self.matches(frame.hwnd){
                self.frame=None;self.last=None;self.candidate=null_mut();self.visible_confirmed=false;self.misses=0;
            }else if unsafe{GetWindow(frame.hwnd,GW_OWNER)!=self.parent}{
                return Err("Windows a détaché la fenêtre du bureau.".into())
            }
        }
        if self.frame.is_none(){
            let hwnd=find_viewer(self.pid,Viewer::Rdp);
            // A security or credential prompt can disable the container just
            // after it first appears. Wait for two consecutive observations.
            if hwnd.is_null()||hwnd!=self.candidate{self.candidate=hwnd;return Ok(false)}
            self.attach(hwnd)?;
        }
        let hwnd=self.frame.as_ref().unwrap().hwnd;
        let mut bounds=RECT::default();
        if unsafe{GetClientRect(self.parent,&mut bounds)}==0{return Err(err(std::io::Error::last_os_error()))}
        let mut target=rect.clip(bounds,unsafe{IsIconic(self.parent)!=0||IsWindowVisible(self.parent)==0});
        let mut origin=POINT{x:target.x,y:target.y};
        if unsafe{ClientToScreen(self.parent,&mut origin)}==0{return Err(err(std::io::Error::last_os_error()))}
        // The parent can move between monitors without any DOM resize.
        target.x=origin.x;target.y=origin.y;
        let changed=self.last!=Some(target);
        if changed{self.misses=0;}
        let flags=SWP_NOZORDER|SWP_NOOWNERZORDER|SWP_NOACTIVATE|SWP_ASYNCWINDOWPOS;
        let frame_flag=if self.last.is_none(){SWP_FRAMECHANGED}else{0};
        if !target.visible{
            if (changed||unsafe{IsWindowVisible(hwnd)!=0}) &&
                unsafe{SetWindowPos(hwnd,null_mut(),0,0,0,0,flags|frame_flag|SWP_HIDEWINDOW|SWP_NOMOVE|SWP_NOSIZE)}==0{
                return Err(err(std::io::Error::last_os_error()))
            }
            self.last=Some(target);
            return Ok(false)
        }
        if !ready_for_embedding(hwnd,Viewer::Rdp){return Ok(false)}
        let mut actual=RECT::default();
        let positioned=unsafe{IsWindowVisible(hwnd)!=0 && GetWindowRect(hwnd,&mut actual)!=0}
            && (actual.left-target.x).abs()<=2 && (actual.top-target.y).abs()<=2
            && (actual.right-actual.left-i32::from(target.width)).abs()<=2
            && (actual.bottom-actual.top-i32::from(target.height)).abs()<=2;
        if !changed&&positioned{
            let first=!self.visible_confirmed;
            self.visible_confirmed=true;self.misses=0;return Ok(first)
        }
        // A successful asynchronous request does not guarantee visibility.
        // If mstsc rejects positioning, preserve the live native session.
        if self.misses>=15{return Err("Windows n’a pas pu positionner le bureau dans l’onglet.".into())}
        if unsafe{SetWindowPos(hwnd,null_mut(),target.x,target.y,target.width.into(),target.height.into(),
            flags|frame_flag|SWP_SHOWWINDOW)}==0{return Err(err(std::io::Error::last_os_error()))}
        self.misses+=1;self.last=Some(target);Ok(false)
    }
}
impl Drop for RdpDesktop {fn drop(&mut self){self.release();}}

pub(crate) struct Embedded{parent:HWND,pid:u32,child:HWND,last:Option<Viewport>,viewer:Viewer}
impl Embedded{
    pub(crate) fn new_vnc(parent:usize,pid:u32)->Result<Self>{Self::for_viewer(parent,pid,Viewer::Vnc)}
    fn for_viewer(parent:usize,pid:u32,viewer:Viewer)->Result<Self>{
        let parent=parent as HWND;
        if !owns(parent,std::process::id()){return Err("Fenêtre principale Windows introuvable.".into())}
        Ok(Self{parent,pid,child:null_mut(),last:None,viewer})
    }
    /// Called only on the session worker. True means a new viewport was attached.
    pub(crate) fn update(&mut self,rect:Viewport)->Result<bool>{
        if !rect.valid(){return Err("Zone RDP intégrée invalide.".into())}
        if !owns(self.parent,std::process::id()){return Err("Fenêtre principale fermée.".into())}
        if !owns(self.child,self.pid)||unsafe{GetParent(self.child)!=self.parent}{
            self.child=null_mut();self.last=None;
        }
        let mut attached=false;
        if self.child.is_null(){
            let hwnd=find_viewer(self.pid,self.viewer);
            if hwnd.is_null(){return Ok(false)} // Credentials/certificate prompts remain native windows.
            attach_owned(hwnd,self.parent,self.pid)?;
            self.child=hwnd;attached=true;
        }
        let mut bounds=RECT::default();
        if unsafe{GetClientRect(self.parent,&mut bounds)}==0{return Err(err(std::io::Error::last_os_error()))}
        let rect=rect.clip(bounds,unsafe{IsIconic(self.parent)!=0});
        if self.last!=Some(rect){
            // Do not activate RDP on tab switch/dialog close. A click gives it focus.
            if rect.visible{
                if unsafe{SetWindowPos(self.child,HWND_TOP,rect.x,rect.y,i32::from(rect.width),i32::from(rect.height),SWP_NOACTIVATE|SWP_NOOWNERZORDER|SWP_ASYNCWINDOWPOS|SWP_SHOWWINDOW)}==0{
                    return Err(err(std::io::Error::last_os_error()))
                }
            }else{
                // Use the same non-activating window-position path for show and hide.
                // ShowWindowAsync alone can leave a cross-process child visible until its queue is serviced.
                if unsafe{SetWindowPos(self.child,null_mut(),0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOZORDER|SWP_NOACTIVATE|SWP_ASYNCWINDOWPOS|SWP_HIDEWINDOW)}==0{
                    return Err(err(std::io::Error::last_os_error()))
                }
            }
            self.last=Some(rect);
        }
        // Reassert hiding if mstsc itself remaps while the tab/dialog is not visible.
        if !rect.visible&&unsafe{IsWindowVisible(self.child)!=0}{
            unsafe{ShowWindowAsync(self.child,SW_HIDE);}
        }
        Ok(attached)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn vnc_viewer_is_not_an_authentication_dialog(){
        assert!(viewer_match(Viewer::Vnc,"vncviewer","server - TigerVNC"));
        assert!(!viewer_match(Viewer::Vnc,"vncviewer","VNC authentication"));
        assert!(!viewer_match(Viewer::Vnc,"TscShellContainerClass","server - TigerVNC"));
        assert!(viewer_match(Viewer::Rdp,"TscShellContainerClass","remote"));
    }
    #[test]fn viewport_bounds_and_clipping(){
        let r=Viewport{x:20,y:30,width:800,height:600,visible:true};
        assert!(r.valid());
        assert!(!Viewport{x:-1,..r}.valid());
        let bounds=RECT{left:0,top:0,right:500,bottom:400};
        let clipped=r.clip(bounds,false);
        assert_eq!((clipped.width,clipped.height),(480,370));
        assert!(!r.clip(bounds,true).visible);
    }
    #[test]fn real_win32_parenting_and_owner_guard(){
        // Real Win32 windows, without a remote server or credentials.
        let class:Vec<u16>="STATIC".encode_utf16().chain(Some(0)).collect();
        unsafe{
            let parent=CreateWindowExW(0,class.as_ptr(),class.as_ptr(),WS_OVERLAPPEDWINDOW,0,0,640,480,null_mut(),null_mut(),null_mut(),null_mut());
            assert!(!parent.is_null());
            let child=CreateWindowExW(0,class.as_ptr(),class.as_ptr(),WS_OVERLAPPEDWINDOW,0,0,320,240,null_mut(),null_mut(),null_mut(),null_mut());
            assert!(!child.is_null());
            let style=GetWindowLongPtrW(child,GWL_STYLE);
            set_long(child,GWL_STYLE,style|WS_DISABLED as isize).unwrap();
            assert!(!ready_for_embedding(child,Viewer::Rdp));
            set_long(child,GWL_STYLE,style).unwrap();
            assert!(ready_for_embedding(child,Viewer::Rdp));
            assert!(attach_owned(child,parent,std::process::id().wrapping_add(1)).is_err());
            attach_owned(child,parent,std::process::id()).unwrap();
            assert_eq!(GetParent(child),parent);
            assert_ne!(GetWindowLongPtrW(child,GWL_STYLE)&WS_CHILD as isize,0);
            assert_eq!(GetWindowLongPtrW(child,GWL_STYLE)&WS_CAPTION as isize,0);
            DestroyWindow(child);DestroyWindow(parent);
        }
    }
    // This ignored fixture is started explicitly by the following test, so the
    // real Windows cross-process behavior is verified without a real RDP server.
    #[test] #[ignore]
    fn mstsc_window_fixture(){
        if std::env::var("ORIGAMISHELL_RDP_FIXTURE").as_deref()!=Ok("1"){return}
        let class:Vec<u16>="TscShellContainerClass".encode_utf16().chain(Some(0)).collect();
        unsafe{
            let instance=windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null_mut());
            let mut wc=WNDCLASSW::default();wc.hInstance=instance;wc.lpfnWndProc=Some(DefWindowProcW);wc.lpszClassName=class.as_ptr();
            assert_ne!(RegisterClassW(&wc),0);
            let hwnd=CreateWindowExW(0,class.as_ptr(),class.as_ptr(),WS_OVERLAPPEDWINDOW|WS_VISIBLE,100,100,400,300,null_mut(),null_mut(),instance,null_mut());
            assert!(!hwnd.is_null());
            let started=std::time::Instant::now();
            let mut message=MSG::default();
            while started.elapsed()<std::time::Duration::from_secs(30)&&IsWindow(hwnd)!=0{
                while PeekMessageW(&mut message,null_mut(),0,0,PM_REMOVE)!=0{TranslateMessage(&message);DispatchMessageW(&message);}
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            if IsWindow(hwnd)!=0{DestroyWindow(hwnd);}
        }
    }
    #[test]
    fn cross_process_viewport_resize_and_hide(){
        use std::{process::{Command,Child,Stdio},time::{Duration,Instant}};
        // The parent is normally Tauri's GUI thread. SetParent may attach input
        // queues, so the fixture must pump its own GUI queue, not merely sleep.
        fn pump(){
            unsafe{
                let mut message=MSG::default();
                while PeekMessageW(&mut message,null_mut(),0,0,PM_REMOVE)!=0{TranslateMessage(&message);DispatchMessageW(&message);}
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        struct Guard{child:Child,parent:HWND}
        impl Drop for Guard{fn drop(&mut self){let _=self.child.kill();let _=self.child.wait();unsafe{DestroyWindow(self.parent);}}}
        let class:Vec<u16>="STATIC".encode_utf16().chain(Some(0)).collect();
        let parent=unsafe{CreateWindowExW(0,class.as_ptr(),class.as_ptr(),WS_POPUP|WS_VISIBLE,0,0,640,480,null_mut(),null_mut(),null_mut(),null_mut())};
        assert!(!parent.is_null());
        let child=Command::new(std::env::current_exe().unwrap())
            .args(["--ignored","--exact","rdp_embed::tests::mstsc_window_fixture"])
            .env("ORIGAMISHELL_RDP_FIXTURE","1").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        let guard=Guard{child,parent};
        let mut viewport=RdpDesktop::new(parent as usize,guard.child.id()).unwrap();
        let mut rect=Viewport{x:30,y:20,width:350,height:240,visible:true};
        let started=Instant::now();
        while !viewport.update(rect).unwrap(){
            assert!(started.elapsed()<Duration::from_secs(10),"la fenêtre fixture mstsc n’a pas été détectée");
            pump();
        }
        let hwnd=viewport.frame.as_ref().unwrap().hwnd;
        assert!(owns(hwnd,guard.child.id()));
        assert_eq!(unsafe{GetWindow(hwnd,GW_OWNER)},parent);
        assert_eq!(unsafe{GetWindowLongPtrW(hwnd,GWL_STYLE)} & WS_CHILD as isize,0);
        assert_eq!(unsafe{GetWindowLongPtrW(hwnd,GWL_EXSTYLE)} & WS_EX_TOPMOST as isize,0);
        let started=Instant::now();
        loop{
            let mut size=RECT::default();unsafe{GetClientRect(hwnd,&mut size);}
            if unsafe{IsWindowVisible(hwnd)}!=0&&size.right==350&&size.bottom==240{break}
            assert!(started.elapsed()<Duration::from_secs(5),"le viewport initial ne s’est pas redimensionné");pump();
        }
        // Simulate mstsc hiding its container after the security warning.
        unsafe{ShowWindowAsync(hwnd,SW_HIDE);}
        let started=Instant::now();
        while unsafe{IsWindowVisible(hwnd)}!=0{
            assert!(started.elapsed()<Duration::from_secs(5),"fixture did not hide");pump();
        }
        while unsafe{IsWindowVisible(hwnd)}==0{
            assert!(started.elapsed()<Duration::from_secs(5),"hidden mstsc did not recover at the same size");
            viewport.update(rect).unwrap();pump();
        }
        rect.visible=false;viewport.update(rect).unwrap();
        let started=Instant::now();
        while unsafe{IsWindowVisible(hwnd)}!=0{
            assert!(started.elapsed()<Duration::from_secs(5),"la fenêtre RDP intégrée reste visible après masquage");pump();viewport.update(rect).unwrap();
        }
        rect.visible=true;rect.width=280;rect.height=200;viewport.update(rect).unwrap();
        let started=Instant::now();
        loop{
            let mut size=RECT::default();
            unsafe{GetClientRect(hwnd,&mut size);}
            if unsafe{IsWindowVisible(hwnd)}!=0&&size.right==280&&size.bottom==200{break}
            assert!(started.elapsed()<Duration::from_secs(5),"le viewport ne s’est pas redimensionné");
            pump();
        }
        unsafe {SetWindowPos(parent,null_mut(),70,50,640,480,SWP_NOZORDER|SWP_NOACTIVATE);}
        let started=Instant::now();
        loop{
            viewport.update(rect).unwrap();pump();
            let mut pos=RECT::default();unsafe{GetWindowRect(hwnd,&mut pos);}
            if pos.left==100&&pos.top==70{break}
            assert!(started.elapsed()<Duration::from_secs(5),"desktop did not follow parent");
        }
        let original=viewport.frame.as_ref().unwrap().style;
        drop(viewport);pump();
        assert!(owns(hwnd,guard.child.id()));
        assert!(unsafe{GetWindow(hwnd,GW_OWNER)}.is_null());
        assert_eq!(unsafe{GetWindowLongPtrW(hwnd,GWL_STYLE)}&WS_CAPTION as isize,original&WS_CAPTION as isize);
        assert_ne!(unsafe{IsWindowVisible(hwnd)},0);
    }

}
