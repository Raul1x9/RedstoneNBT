use std::io::{Read, Write};

use flate2::read::{DeflateDecoder, GzDecoder, ZlibDecoder};
use flate2::write::{DeflateEncoder, GzEncoder, ZlibEncoder};
use flate2::Compression as FlateCompression;
use xxhash_rust::xxh32::xxh32;

use crate::error::{NbtError, Result};
use crate::tag::Compression;

/// `lz4-java` `LZ4BlockInputStream` / `LZ4BlockOutputStream` constants used by Minecraft Java 1.20.5+ (type 4).
const LZ4_BLOCK_MAGIC: &[u8; 8] = b"LZ4Block";
const LZ4_HEADER_LEN: usize = 21;
const LZ4_METHOD_RAW: u8 = 0x10;
const LZ4_METHOD_LZ4: u8 = 0x20;
const LZ4_DEFAULT_BLOCK_SIZE: usize = 64 * 1024; // 64 KiB -> compressionLevel nibble = 6 (16 - 10)
const LZ4_MAX_SINGLE_BLOCK_SIZE: usize = 32 * 1024 * 1024; // lz4-java max block size is 32 MiB
const LZ4_MAX_TOTAL_OUTPUT_SIZE: usize = 512 * 1024 * 1024; // 512 MiB OOM safety guard
const LZ4_DEFAULT_SEED: u32 = 0x9747_b28c;
const LZ4_CHECKSUM_MASK: u32 = 0x0fff_ffff;

/// Detects compression from leading magic bytes.
pub fn detect_compression(data: &[u8]) -> Compression {
    if data.len() >= 2 && data[0] == 0x1F && data[1] == 0x8B {
        return Compression::GZip;
    }
    if data.len() >= 2
        && data[0] == 0x78
        && ((data[0] as u16) * 256 + (data[1] as u16)) % 31 == 0
    {
        return Compression::Zlib;
    }
    if data.len() >= 8 && &data[..8] == LZ4_BLOCK_MAGIC {
        return Compression::Lz4Block;
    }
    Compression::None
}

pub fn decompress(data: &[u8], compression: Compression) -> Result<Vec<u8>> {
    match compression {
        Compression::None => Ok(data.to_vec()),
        Compression::GZip => {
            let mut dec = GzDecoder::new(data);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| NbtError::Compression(format!("GZip decompress failed: {e}")))?;
            Ok(out)
        }
        Compression::Zlib => {
            let mut dec = ZlibDecoder::new(data);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| NbtError::Compression(format!("Zlib decompress failed: {e}")))?;
            Ok(out)
        }
        Compression::Deflate => {
            let mut dec = DeflateDecoder::new(data);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| NbtError::Compression(format!("Deflate decompress failed: {e}")))?;
            Ok(out)
        }
        Compression::Lz4Block => decompress_lz4_java_block(data),
    }
}

pub fn compress(data: &[u8], compression: Compression) -> Result<Vec<u8>> {
    match compression {
        Compression::None => Ok(data.to_vec()),
        Compression::GZip => {
            let mut enc = GzEncoder::new(Vec::new(), FlateCompression::default());
            enc.write_all(data)
                .map_err(|e| NbtError::Compression(format!("GZip compress failed: {e}")))?;
            enc.finish()
                .map_err(|e| NbtError::Compression(format!("GZip finish failed: {e}")))
        }
        Compression::Zlib => {
            let mut enc = ZlibEncoder::new(Vec::new(), FlateCompression::default());
            enc.write_all(data)
                .map_err(|e| NbtError::Compression(format!("Zlib compress failed: {e}")))?;
            enc.finish()
                .map_err(|e| NbtError::Compression(format!("Zlib finish failed: {e}")))
        }
        Compression::Deflate => {
            let mut enc = DeflateEncoder::new(Vec::new(), FlateCompression::default());
            enc.write_all(data)
                .map_err(|e| NbtError::Compression(format!("Deflate compress failed: {e}")))?;
            enc.finish()
                .map_err(|e| NbtError::Compression(format!("Deflate finish failed: {e}")))
        }
        Compression::Lz4Block => compress_lz4_java_block(data),
    }
}

/// Decompresses a `lz4-java` `LZ4BlockInputStream` payload (Minecraft Java 1.20.5+ region type 4).
pub fn decompress_lz4_java_block(input: &[u8]) -> Result<Vec<u8>> {
    let mut pos = 0usize;
    let mut output = Vec::new();

    while pos < input.len() {
        if input.len() - pos < LZ4_HEADER_LEN {
            return Err(NbtError::InvalidLz4Block(
                "Truncated LZ4Block header".to_string(),
            ));
        }

        if &input[pos..pos + 8] != LZ4_BLOCK_MAGIC {
            return Err(NbtError::InvalidLz4Block(
                "Missing 'LZ4Block' magic bytes".to_string(),
            ));
        }

        let token = input[pos + 8];
        let method = token & 0xF0;
        let compressed_len =
            u32::from_le_bytes(input[pos + 9..pos + 13].try_into().unwrap()) as usize;
        let decompressed_len =
            u32::from_le_bytes(input[pos + 13..pos + 17].try_into().unwrap()) as usize;
        let stored_checksum = u32::from_le_bytes(input[pos + 17..pos + 21].try_into().unwrap());
        pos += LZ4_HEADER_LEN;

        // End-of-stream block marker in lz4-java:
        if compressed_len == 0 && decompressed_len == 0 && stored_checksum == 0 {
            break;
        }

        if decompressed_len > LZ4_MAX_SINGLE_BLOCK_SIZE {
            return Err(NbtError::InvalidLz4Block(format!(
                "LZ4Block decompressed_len ({decompressed_len}) exceeds 32 MiB limit"
            )));
        }
        if output
            .len()
            .checked_add(decompressed_len)
            .is_none_or(|total| total > LZ4_MAX_TOTAL_OUTPUT_SIZE)
        {
            return Err(NbtError::InvalidLz4Block(
                "LZ4Block total decompressed size exceeds 512 MiB limit".to_string(),
            ));
        }

        if input.len() - pos < compressed_len {
            return Err(NbtError::InvalidLz4Block(
                "Truncated LZ4Block payload".to_string(),
            ));
        }

        let block_data = &input[pos..pos + compressed_len];
        pos += compressed_len;

        let start_out = output.len();
        match method {
            LZ4_METHOD_RAW => {
                if compressed_len != decompressed_len {
                    return Err(NbtError::InvalidLz4Block(format!(
                        "RAW block length mismatch: compressed={compressed_len}, decompressed={decompressed_len}"
                    )));
                }
                output.extend_from_slice(block_data);
            }
            LZ4_METHOD_LZ4 => {
                output.resize(start_out + decompressed_len, 0);
                let actual = lz4_flex::block::decompress_into(
                    block_data,
                    &mut output[start_out..start_out + decompressed_len],
                )
                .map_err(|e| NbtError::InvalidLz4Block(format!("LZ4 block decode failed: {e}")))?;
                if actual != decompressed_len {
                    return Err(NbtError::InvalidLz4Block(format!(
                        "Decoded length mismatch: expected={decompressed_len}, actual={actual}"
                    )));
                }
            }
            other => {
                return Err(NbtError::InvalidLz4Block(format!(
                    "Unsupported LZ4Block compression method: 0x{other:02X}"
                )));
            }
        }

        let computed = xxh32(&output[start_out..], LZ4_DEFAULT_SEED) & LZ4_CHECKSUM_MASK;
        if computed != stored_checksum {
            return Err(NbtError::InvalidLz4Block(format!(
                "Checksum mismatch: stored=0x{stored_checksum:08X}, computed=0x{computed:08X}"
            )));
        }
    }

    Ok(output)
}

/// Compresses data into `lz4-java` `LZ4BlockOutputStream` format (compatible with Minecraft Java 1.20.5+ type 4).
pub fn compress_lz4_java_block(input: &[u8]) -> Result<Vec<u8>> {
    // compressionLevel = max(10, ceil(log2(65536))) - 10 = 6
    let level_nibble: u8 = 6;
    let mut out = Vec::with_capacity(input.len() + LZ4_HEADER_LEN * 2);
    let mut comp_buf = vec![0u8; lz4_flex::block::get_maximum_output_size(LZ4_DEFAULT_BLOCK_SIZE)];

    for chunk in input.chunks(LZ4_DEFAULT_BLOCK_SIZE) {
        let checksum = xxh32(chunk, LZ4_DEFAULT_SEED) & LZ4_CHECKSUM_MASK;
        let max_len = lz4_flex::block::get_maximum_output_size(chunk.len());
        if comp_buf.len() < max_len {
            comp_buf.resize(max_len, 0);
        }

        let comp_len = lz4_flex::block::compress_into(chunk, &mut comp_buf)
            .map_err(|e| NbtError::InvalidLz4Block(format!("LZ4 compress failed: {e}")))?;

        if comp_len < chunk.len() {
            out.extend_from_slice(LZ4_BLOCK_MAGIC);
            out.push(LZ4_METHOD_LZ4 | level_nibble);
            out.extend_from_slice(&(comp_len as u32).to_le_bytes());
            out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            out.extend_from_slice(&checksum.to_le_bytes());
            out.extend_from_slice(&comp_buf[..comp_len]);
        } else {
            out.extend_from_slice(LZ4_BLOCK_MAGIC);
            out.push(LZ4_METHOD_RAW | level_nibble);
            out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            out.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
            out.extend_from_slice(&checksum.to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }

    // End-of-stream block marker required by LZ4BlockInputStream.
    out.extend_from_slice(LZ4_BLOCK_MAGIC);
    out.push(LZ4_METHOD_RAW | level_nibble);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());

    Ok(out)
}
