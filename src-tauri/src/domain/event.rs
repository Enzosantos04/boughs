#[derive(Debug)]
pub enum SessionEvent {
    Output(Vec<u8>),
    Exited { code: Option<u32> },
}
