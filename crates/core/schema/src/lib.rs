pub mod zexium {
    pub mod v1 {
        include!(concat!(env!("OUT_DIR"), "/zexium.v1.rs"));
    }
}

pub use zexium::v1::*;
