pub mod zexium {
    pub mod v1 {
        // protobuf から生成するコードは静的解析の対象外。
        #![allow(clippy::all, clippy::pedantic, clippy::nursery)]
        include!(concat!(env!("OUT_DIR"), "/zexium.v1.rs"));
    }
}

pub use zexium::v1::*;
