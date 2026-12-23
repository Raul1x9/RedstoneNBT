use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::codec::compression::{compress, decompress};
use crate::codec::{parse_decompressed_nbt, write_uncompressed_nbt};
use crate::error::{NbtError, Result};
use crate::tag::{Compression, Endian, NbtDocument};

pub const STANDARD_SECTOR_BYTES: usize = 4096;
pub const CUBIC_SECTOR_BYTES: usize = 256;
pub const REGION_CHUNKS_PER_AXIS: usize = 32;
pub const REGION_CHUNK_COUNT: usize = REGION_CHUNKS_PER_AXIS * REGION_CHUNKS_PER_AXIS;
const CHUNK_HEADER_SIZE: usize = 5;

const COMP_GZIP: u8 = 1;
const COMP_ZLIB: u8 = 2;
const COMP_NONE: u8 = 3;
const COMP_LZ4: u8 = 4;
const EXTERNAL_FLAG: u8 = 0x80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionKind {
    /// Standard Anvil (`.mca`) or McRegion (`.mcr`), 4096-byte sectors.
    Standard,
    /// Cubic Chunks (`r2.<x>.<y>.<z>.mc[ar]`), 256-byte sectors.
    Cubic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegionCoords {
    pub x: i32,
    pub y: Option<i32>,
    pub z: i32,
}

/// Checks whether a filename matches standard `.mca` / `.mcr` region files.
pub fn is_standard_region_filename(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    if parse_cubic_region_coords(name).is_some() {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".mca") || lower.ends_with(".mcr")
}

/// Checks whether a filename matches Cubic Chunks `r2.<x>.<y>.<z>.mc[ar]`.
pub fn is_cubic_region_filename(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    parse_cubic_region_coords(name).is_some()
}

/// Parses `r.<x>.<z>.mca` or `r.<x>.<z>.mcr`.
pub fn parse_standard_region_coords(file_name: &str) -> Option<RegionCoords> {
    let parts: Vec<&str> = file_name.split('.').collect();
    if parts.len() != 4 || parts[0] != "r" {
        return None;
    }
    let ext = parts[3].to_ascii_lowercase();
    if ext != "mca" && ext != "mcr" {
        return None;
    }
    let x = parts[1].parse::<i32>().ok()?;
    let z = parts[2].parse::<i32>().ok()?;
    Some(RegionCoords { x, y: None, z })
}

/// Parses `r2.<x>.<y>.<z>.mca` or `r2.<x>.<y>.<z>.mcr`.
pub fn parse_cubic_region_coords(file_name: &str) -> Option<RegionCoords> {
    let parts: Vec<&str> = file_name.split('.').collect();
    if parts.len() != 5 || parts[0] != "r2" {
        return None;
    }
    let ext = parts[4].to_ascii_lowercase();
    if ext != "mca" && ext != "mcr" {
        return None;
    }
    let x = parts[1].parse::<i32>().ok()?;
    let y = parts[2].parse::<i32>().ok()?;
    let z = parts[3].parse::<i32>().ok()?;
    Some(RegionCoords { x, y: Some(y), z })
}

/// Native Anvil / McRegion / Cubic Chunks file reader & writer.
/// Supports GZip (1), Zlib (2), Uncompressed (3), LZ4Block (4, MC 1.20.5+),
/// and external `.mcc` overflow chunks (`version | 0x80`, MC 1.15+).
pub struct RegionFile {
    path: PathBuf,
    kind: RegionKind,
    sector_bytes: usize,
    coords: Option<RegionCoords>,
    offsets: Vec<u32>,
    timestamps: Vec<u32>,
    sector_free: Vec<bool>,
}

impl RegionFile {
    pub fn open(path: &Path, kind: RegionKind) -> Result<Self> {
        let sector_bytes = match kind {
            RegionKind::Standard => STANDARD_SECTOR_BYTES,
            RegionKind::Cubic => CUBIC_SECTOR_BYTES,
        };
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let coords = match kind {
            RegionKind::Standard => parse_standard_region_coords(file_name),
            RegionKind::Cubic => parse_cubic_region_coords(file_name),
        };

        let mut rf = Self {
            path: path.to_path_buf(),
            kind,
            sector_bytes,
            coords,
            offsets: vec![0u32; REGION_CHUNK_COUNT],
            timestamps: vec![0u32; REGION_CHUNK_COUNT],
            sector_free: Vec::new(),
        };
        rf.load_header()?;
        Ok(rf)
    }

    /// Creates a new empty region file (8 KiB header) on disk.
    pub fn create(path: &Path, kind: RegionKind) -> Result<Self> {
        let sector_bytes = match kind {
            RegionKind::Standard => STANDARD_SECTOR_BYTES,
            RegionKind::Cubic => CUBIC_SECTOR_BYTES,
        };
        let header_bytes = Self::header_byte_len(sector_bytes);
        let mut f = File::create(path)?;
        f.write_all(&vec![0u8; header_bytes])?;
        f.flush()?;
        Self::open(path, kind)
    }

    #[inline]
    fn header_byte_len(sector_bytes: usize) -> usize {
        // Standard: 2 sectors (4096 * 2 = 8192 bytes) for 1024 offsets + 1024 timestamps.
        // Cubic: 1024 offsets + 1024 timestamps = 8192 bytes (32 sectors of 256 bytes).
        let raw = REGION_CHUNK_COUNT * 4 * 2;
        raw.div_ceil(sector_bytes) * sector_bytes
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn kind(&self) -> RegionKind {
        self.kind
    }

    pub fn coords(&self) -> Option<RegionCoords> {
        self.coords
    }

    fn load_header(&mut self) -> Result<()> {
        let mut f = File::open(&self.path)?;
        let file_len = f.metadata()?.len() as usize;
        let min_header = Self::header_byte_len(self.sector_bytes);

        if file_len == 0 {
            self.sector_free = vec![false; min_header / self.sector_bytes];
            return Ok(());
        }

        if file_len < min_header {
            return Err(NbtError::InvalidRegion(format!(
                "File too small ({file_len} bytes, expected at least {min_header})"
            )));
        }

        let mut header_buf = vec![0u8; REGION_CHUNK_COUNT * 4 * 2];
        f.seek(SeekFrom::Start(0))?;
        f.read_exact(&mut header_buf)?;

        let total_sectors = file_len.div_ceil(self.sector_bytes);
        let header_sectors = min_header / self.sector_bytes;
        self.sector_free = vec![true; total_sectors];
        for s in 0..header_sectors.min(total_sectors) {
            self.sector_free[s] = false;
        }

        for i in 0..REGION_CHUNK_COUNT {
            let off = u32::from_be_bytes(header_buf[i * 4..i * 4 + 4].try_into().unwrap());
            self.offsets[i] = off;
            if off != 0 {
                let sector_num = (off >> 8) as usize;
                let sector_count = (off & 0xFF) as usize;
                if sector_num >= header_sectors && sector_num + sector_count <= total_sectors {
                    for s in sector_num..sector_num + sector_count {
                        self.sector_free[s] = false;
                    }
                }
            }
        }

        let ts_base = REGION_CHUNK_COUNT * 4;
        for i in 0..REGION_CHUNK_COUNT {
            let ts = u32::from_be_bytes(
                header_buf[ts_base + i * 4..ts_base + i * 4 + 4]
                    .try_into()
                    .unwrap(),
            );
            self.timestamps[i] = ts;
        }

        Ok(())
    }

    #[inline]
    fn chunk_index(x: usize, z: usize) -> Option<usize> {
        if x < REGION_CHUNKS_PER_AXIS && z < REGION_CHUNKS_PER_AXIS {
            Some(x + z * REGION_CHUNKS_PER_AXIS)
        } else {
            None
        }
    }

    pub fn has_chunk(&self, x: usize, z: usize) -> bool {
        let Some(idx) = Self::chunk_index(x, z) else {
            return false;
        };
        let off = self.offsets[idx];
        if off == 0 {
            return false;
        }
        let header_sectors = Self::header_byte_len(self.sector_bytes) / self.sector_bytes;
        let sector_num = (off >> 8) as usize;
        let sector_count = (off & 0xFF) as usize;
        sector_num >= header_sectors
            && sector_count > 0
            && sector_num + sector_count <= self.sector_free.len()
    }

    pub fn timestamp(&self, x: usize, z: usize) -> u32 {
        Self::chunk_index(x, z)
            .map(|idx| self.timestamps[idx])
            .unwrap_or(0)
    }

    /// Returns all present `(x, z)` chunk coordinates in `(x: 0..32, z: 0..32)` order (matching `.NET`).
    pub fn present_chunks(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for x in 0..REGION_CHUNKS_PER_AXIS {
            for z in 0..REGION_CHUNKS_PER_AXIS {
                if self.has_chunk(x, z) {
                    out.push((x, z));
                }
            }
        }
        out
    }

    /// Formats the chunk label identically to Redstone NBT v1.0.2.
    pub fn chunk_display_name(&self, x: usize, z: usize) -> String {
        if let Some(coords) = self.coords {
            let wx = coords.x * 32 + x as i32;
            let wz = coords.z * 32 + z as i32;
            format!("Chunk [{x}, {z}]        in world at ({wx}, {wz})")
        } else {
            format!("Chunk [{x}, {z}]")
        }
    }

    fn external_chunk_path(&self, x: usize, z: usize) -> Option<PathBuf> {
        let coords = self.coords?;
        let wx = coords.x * 32 + x as i32;
        let wz = coords.z * 32 + z as i32;
        let dir = self.path.parent()?;
        Some(dir.join(format!("c.{wx}.{wz}.mcc")))
    }

    /// Reads and parses a single chunk's NBT document on demand.
    pub fn read_chunk(&self, x: usize, z: usize) -> Result<Option<NbtDocument>> {
        let mut f = File::open(&self.path)?;
        self.read_chunk_with_file(&mut f, x, z)
    }

    /// Opens the underlying region file for batch/streaming chunk reads using a single OS file handle.
    pub fn open_read_handle(&self) -> Result<File> {
        Ok(File::open(&self.path)?)
    }

    /// Reads and parses a single chunk reusing an already-open `File` handle (avoids repeated `open()` syscalls).
    pub fn read_chunk_with_file(
        &self,
        f: &mut File,
        x: usize,
        z: usize,
    ) -> Result<Option<NbtDocument>> {
        if !self.has_chunk(x, z) {
            return Ok(None);
        }
        let Some(idx) = Self::chunk_index(x, z) else {
            return Ok(None);
        };
        let off = self.offsets[idx];
        let sector_num = (off >> 8) as usize;
        let sector_count = (off & 0xFF) as usize;

        let byte_offset = (sector_num * self.sector_bytes) as u64;
        f.seek(SeekFrom::Start(byte_offset))?;

        let mut hdr = [0u8; CHUNK_HEADER_SIZE];
        f.read_exact(&mut hdr)?;
        let length = u32::from_be_bytes(hdr[0..4].try_into().unwrap()) as usize;
        let version_byte = hdr[4];

        let is_external = (version_byte & EXTERNAL_FLAG) != 0;
        let comp_code = version_byte & !EXTERNAL_FLAG;
        let compression = decode_compression_code(comp_code)?;

        let compressed_bytes = if is_external {
            let ext_path = self.external_chunk_path(x, z).ok_or_else(|| {
                NbtError::InvalidRegion(format!(
                    "External chunk flag set for ({x},{z}) but region coordinates could not be resolved"
                ))
            })?;
            fs::read(&ext_path)?
        } else {
            if length == 0 || length > sector_count * self.sector_bytes {
                return Err(NbtError::InvalidRegion(format!(
                    "Invalid chunk ({x},{z}) length {length} for {sector_count} sectors"
                )));
            }
            let payload_len = length - 1;
            let mut buf = vec![0u8; payload_len];
            f.read_exact(&mut buf)?;
            buf
        };

        let decompressed = decompress(&compressed_bytes, compression)?;
        let mut doc = parse_decompressed_nbt(&decompressed, compression)?;
        doc.format.endian = Endian::Big;
        doc.format.compression = compression;
        Ok(Some(doc))
    }

    /// Writes a chunk back into the region file (or external `.mcc` if > 255 sectors),
    /// preserving the chunk's compression format (defaulting to Zlib type 2).
    pub fn write_chunk(&mut self, x: usize, z: usize, doc: &NbtDocument) -> Result<()> {
        let idx = Self::chunk_index(x, z).ok_or_else(|| {
            NbtError::InvalidRegion(format!("Chunk coordinates ({x},{z}) out of bounds"))
        })?;

        let compression = match doc.format.compression {
            Compression::GZip => Compression::GZip,
            Compression::Zlib | Compression::Deflate => Compression::Zlib,
            Compression::None => Compression::None,
            Compression::Lz4Block => Compression::Lz4Block,
        };
        let comp_code = encode_compression_code(compression);

        let uncompressed = write_uncompressed_nbt(doc)?;
        let compressed = compress(&uncompressed, compression)?;

        let mut f = OpenOptions::new().read(true).write(true).open(&self.path)?;

        // Ensure file is padded to a multiple of `sector_bytes` (fixing Substrate's original bug!).
        let file_len = f.metadata()?.len() as usize;
        let min_header = Self::header_byte_len(self.sector_bytes);
        if file_len < min_header {
            f.seek(SeekFrom::End(0))?;
            f.write_all(&vec![0u8; min_header - file_len])?;
        } else {
            let rem = file_len % self.sector_bytes;
            if rem != 0 {
                let pad = self.sector_bytes - rem;
                f.seek(SeekFrom::End(0))?;
                f.write_all(&vec![0u8; pad])?;
            }
        }

        let current_sectors = (f.metadata()?.len() as usize) / self.sector_bytes;
        if self.sector_free.len() < current_sectors {
            self.sector_free.resize(current_sectors, true);
        }

        let total_needed_bytes = compressed.len() + CHUNK_HEADER_SIZE;
        let sectors_needed = total_needed_bytes.div_ceil(self.sector_bytes);

        let timestamp = now_unix_secs();

        if sectors_needed >= 256 {
            // Overflow to external c.<wx>.<wz>.mcc file (MC 1.15+ standard)!
            let ext_path = self
                .external_chunk_path(x, z)
                .ok_or(NbtError::ChunkTooLarge {
                    x: x as i32,
                    z: z as i32,
                })?;
            fs::write(&ext_path, &compressed)?;

            // Allocate 1 sector in the .mca file with 1-byte header pointing externally.
            let sector_num = self.allocate_sectors(&mut f, idx, 1)?;
            f.seek(SeekFrom::Start((sector_num * self.sector_bytes) as u64))?;
            f.write_all(&1u32.to_be_bytes())?;
            f.write_all(&[comp_code | EXTERNAL_FLAG])?;

            self.write_offset(&mut f, idx, ((sector_num as u32) << 8) | 1)?;
            self.write_timestamp(&mut f, idx, timestamp)?;
            f.flush()?;
            return Ok(());
        }

        // Remove any stale external .mcc file if chunk shrunk back below 1 MiB.
        if let Some(ext_path) = self.external_chunk_path(x, z) {
            if ext_path.exists() {
                let _ = fs::remove_file(ext_path);
            }
        }

        let sector_num = self.allocate_sectors(&mut f, idx, sectors_needed)?;
        f.seek(SeekFrom::Start((sector_num * self.sector_bytes) as u64))?;
        let chunk_len = (compressed.len() + 1) as u32;
        f.write_all(&chunk_len.to_be_bytes())?;
        f.write_all(&[comp_code])?;
        f.write_all(&compressed)?;

        // Zero-pad remaining bytes in the last allocated sector
        let written = CHUNK_HEADER_SIZE + compressed.len();
        let allocated_bytes = sectors_needed * self.sector_bytes;
        if allocated_bytes > written {
            f.write_all(&vec![0u8; allocated_bytes - written])?;
        }

        self.write_offset(
            &mut f,
            idx,
            ((sector_num as u32) << 8) | (sectors_needed as u32),
        )?;
        self.write_timestamp(&mut f, idx, timestamp)?;
        f.flush()?;
        Ok(())
    }

    /// Deletes a chunk from the region file (and removes any external `.mcc` file).
    pub fn delete_chunk(&mut self, x: usize, z: usize) -> Result<()> {
        let Some(idx) = Self::chunk_index(x, z) else {
            return Ok(());
        };
        let off = self.offsets[idx];
        if off == 0 {
            return Ok(());
        }

        let sector_num = (off >> 8) as usize;
        let sector_count = (off & 0xFF) as usize;

        let mut f = OpenOptions::new().read(true).write(true).open(&self.path)?;

        let header_sectors = Self::header_byte_len(self.sector_bytes) / self.sector_bytes;
        if sector_num >= header_sectors
            && sector_count > 0
            && sector_num + sector_count <= self.sector_free.len()
        {
            f.seek(SeekFrom::Start((sector_num * self.sector_bytes) as u64))?;
            f.write_all(&vec![0u8; sector_count * self.sector_bytes])?;
            for s in sector_num..sector_num + sector_count {
                self.sector_free[s] = true;
            }
        }

        if let Some(ext_path) = self.external_chunk_path(x, z) {
            if ext_path.exists() {
                let _ = fs::remove_file(ext_path);
            }
        }

        self.write_offset(&mut f, idx, 0)?;
        self.write_timestamp(&mut f, idx, 0)?;
        f.flush()?;
        Ok(())
    }

    fn allocate_sectors(
        &mut self,
        f: &mut File,
        idx: usize,
        sectors_needed: usize,
    ) -> Result<usize> {
        let header_sectors = Self::header_byte_len(self.sector_bytes) / self.sector_bytes;
        let old_off = self.offsets[idx];
        let old_sector = (old_off >> 8) as usize;
        let old_count = (old_off & 0xFF) as usize;
        let old_valid = old_sector >= header_sectors
            && old_count > 0
            && old_sector + old_count <= self.sector_free.len();

        // Reuse exact slot in-place if size matches and slot is valid (never overwrite header!)
        if old_valid && old_count == sectors_needed {
            return Ok(old_sector);
        }

        // Free old sectors
        if old_valid {
            for s in old_sector..old_sector + old_count {
                self.sector_free[s] = true;
            }
        }

        // Scan for contiguous free run
        let mut run_start = 0usize;
        let mut run_len = 0usize;
        for (i, &is_free) in self.sector_free.iter().enumerate() {
            if is_free {
                if run_len == 0 {
                    run_start = i;
                }
                run_len += 1;
                if run_len >= sectors_needed {
                    for s in run_start..run_start + sectors_needed {
                        self.sector_free[s] = false;
                    }
                    return Ok(run_start);
                }
            } else {
                run_len = 0;
            }
        }

        // Grow file at EOF
        let new_sector = self.sector_free.len();
        f.seek(SeekFrom::End(0))?;
        f.write_all(&vec![0u8; sectors_needed * self.sector_bytes])?;
        for _ in 0..sectors_needed {
            self.sector_free.push(false);
        }
        Ok(new_sector)
    }

    fn write_offset(&mut self, f: &mut File, idx: usize, offset: u32) -> Result<()> {
        self.offsets[idx] = offset;
        f.seek(SeekFrom::Start((idx * 4) as u64))?;
        f.write_all(&offset.to_be_bytes())?;
        Ok(())
    }

    fn write_timestamp(&mut self, f: &mut File, idx: usize, timestamp: u32) -> Result<()> {
        self.timestamps[idx] = timestamp;
        let ts_base = REGION_CHUNK_COUNT * 4;
        f.seek(SeekFrom::Start((ts_base + idx * 4) as u64))?;
        f.write_all(&timestamp.to_be_bytes())?;
        Ok(())
    }
}

fn decode_compression_code(code: u8) -> Result<Compression> {
    match code {
        COMP_GZIP => Ok(Compression::GZip),
        COMP_ZLIB => Ok(Compression::Zlib),
        COMP_NONE => Ok(Compression::None),
        COMP_LZ4 => Ok(Compression::Lz4Block),
        other => Err(NbtError::InvalidRegion(format!(
            "Unknown chunk compression scheme: {other}"
        ))),
    }
}

fn encode_compression_code(compression: Compression) -> u8 {
    match compression {
        Compression::GZip => COMP_GZIP,
        Compression::Zlib | Compression::Deflate => COMP_ZLIB,
        Compression::None => COMP_NONE,
        Compression::Lz4Block => COMP_LZ4,
    }
}

fn now_unix_secs() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0)
}
