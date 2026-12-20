use serde::Deserialize;
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Viewport {pub x:i32,pub y:i32,pub width:u16,pub height:u16,pub visible:bool}
