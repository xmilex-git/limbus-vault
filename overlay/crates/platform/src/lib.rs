//! Windows 기능을 감싼 층. 창 찾기, 캡처, 그림 파일.

pub mod crystal;
pub mod gdi;
pub mod glass;
pub mod image;
pub mod laid;
pub mod layered;
pub mod live;
pub mod net;
pub mod ocr;
pub mod paint;
pub mod wgc;
pub mod window;

pub use vision::frame::{Area, Frame, Line};
