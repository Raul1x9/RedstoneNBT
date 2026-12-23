use thiserror::Error;

#[derive(Debug, Error)]
pub enum NbtError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unexpected end of stream while reading NBT data")]
    UnexpectedEof,

    #[error("Invalid NBT tag type ID: {0}")]
    InvalidTagType(u8),

    #[error("Invalid root tag: expected TAG_Compound (10), got {0}")]
    InvalidRootTag(u8),

    #[error("Invalid negative or out-of-bounds length: {0}")]
    InvalidLength(i64),

    #[error("Invalid UTF-8 / MUTF-8 string: {0}")]
    InvalidString(String),

    #[error("Maximum NBT nesting depth exceeded ({0})")]
    MaxDepthExceeded(usize),

    #[error("Compression/decompression error: {0}")]
    Compression(String),

    #[error("Invalid LZ4Block header or checksum mismatch: {0}")]
    InvalidLz4Block(String),

    #[error("Invalid region file: {0}")]
    InvalidRegion(String),

    #[error("Chunk ({x}, {z}) exceeds maximum inline sector count and could not be written externally")]
    ChunkTooLarge { x: i32, z: i32 },

    #[error("Bedrock LevelDB error: {0}")]
    LevelDb(String),

    #[error("Invalid tag value for {tag_type}: {input}")]
    InvalidValue { tag_type: &'static str, input: String },

    #[error("Duplicate tag name '{0}' in compound")]
    DuplicateTagName(String),

    #[error("Invalid operation: {0}")]
    InvalidOperation(String),

    #[error("Node not found: {0}")]
    NodeNotFound(u64),
}

pub type Result<T> = std::result::Result<T, NbtError>;
