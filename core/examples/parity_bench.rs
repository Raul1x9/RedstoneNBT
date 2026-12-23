use std::env;
use std::fs;
use std::path::Path;
use std::time::Instant;

use indexmap::IndexMap;
use redstone_nbt_core::codec::{read_nbt_file, write_nbt_file};
use redstone_nbt_core::region::{RegionFile, RegionKind};
use redstone_nbt_core::tag::{
    BedrockHeader, Compression, Endian, NbtDocument, NbtFormat, TagType, TagValue,
};
use redstone_nbt_core::tree::Workspace;

fn peak_rss_kb() -> u64 {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(val) = rest.split_whitespace().next() {
                    return val.parse().unwrap_or(0);
                }
            }
        }
    }
    0
}

fn generate_fixtures(dir: &Path) {
    let region_dir = dir.join("region");
    fs::create_dir_all(&region_dir).unwrap();

    // 1. Java GZip level.dat
    let mut data = IndexMap::new();
    data.insert("LevelName".into(), TagValue::String("ParityTestWorld".into()));
    data.insert("DataVersion".into(), TagValue::Int(4671));
    data.insert("RandomSeed".into(), TagValue::Long(8877665544332211));
    data.insert("hardcore".into(), TagValue::Byte(1));
    data.insert("DayTime".into(), TagValue::Long(12000));
    data.insert("BorderSize".into(), TagValue::Double(59999968.0));
    let mut root = IndexMap::new();
    root.insert("Data".into(), TagValue::Compound(data));
    write_nbt_file(
        &dir.join("level.dat"),
        &NbtDocument {
            root_name: String::new(),
            root,
            format: NbtFormat {
                endian: Endian::Big,
                compression: Compression::GZip,
                bedrock_header: None,
                nameless_root: false,
            },
        },
    )
    .unwrap();

    // 2. Bedrock level.dat (8-byte header)
    let mut broot = IndexMap::new();
    broot.insert("LevelName".into(), TagValue::String("BedrockParityWorld".into()));
    broot.insert("StorageVersion".into(), TagValue::Int(10));
    broot.insert("GameType".into(), TagValue::Int(1));
    write_nbt_file(
        &dir.join("bedrock_level.dat"),
        &NbtDocument {
            root_name: String::new(),
            root: broot,
            format: NbtFormat {
                endian: Endian::Little,
                compression: Compression::None,
                bedrock_header: Some(BedrockHeader { storage_version: 10 }),
                nameless_root: false,
            },
        },
    )
    .unwrap();

    // 3. Dense 256-chunk Anvil region file (r.0.0.mca)
    let mca_path = region_dir.join("r.0.0.mca");
    let mut rf = RegionFile::create(&mca_path, RegionKind::Standard).unwrap();
    let chunk_fmt = NbtFormat {
        endian: Endian::Big,
        compression: Compression::Zlib,
        bedrock_header: None,
        nameless_root: false,
    };

    for x in 0..16usize {
        for z in 0..16usize {
            let mut croot = IndexMap::new();
            croot.insert("DataVersion".into(), TagValue::Int(4671));
            croot.insert("xPos".into(), TagValue::Int(x as i32));
            croot.insert("zPos".into(), TagValue::Int(z as i32));
            croot.insert("Status".into(), TagValue::String("minecraft:full".into()));

            // 16 chunk sections with 256-long block state arrays each (~40 KB raw per chunk -> ~10 MB total!)
            let mut sections = Vec::with_capacity(16);
            for y in -4..12i8 {
                let mut sec = IndexMap::new();
                sec.insert("Y".into(), TagValue::Byte(y));
                let mut states = IndexMap::new();
                states.insert(
                    "data".into(),
                    TagValue::LongArray(vec![0x1122_3344_5566_7788i64; 256]),
                );
                let mut pal_entry = IndexMap::new();
                pal_entry.insert("Name".into(), TagValue::String("minecraft:stone".into()));
                states.insert(
                    "palette".into(),
                    TagValue::List {
                        element_type: TagType::Compound,
                        elements: vec![TagValue::Compound(pal_entry)],
                    },
                );
                sec.insert("block_states".into(), TagValue::Compound(states));
                sections.push(TagValue::Compound(sec));
            }
            croot.insert(
                "sections".into(),
                TagValue::List {
                    element_type: TagType::Compound,
                    elements: sections,
                },
            );

            // Plant 4 diamond treasures in specific chunks
            if (x == 3 && z == 5)
                || (x == 8 && z == 8)
                || (x == 12 && z == 1)
                || (x == 15 && z == 15)
            {
                croot.insert(
                    "SpecialTreasure".into(),
                    TagValue::String(format!("DiamondCore_{x}_{z}")),
                );
            }

            rf.write_chunk(
                x,
                z,
                &NbtDocument {
                    root_name: String::new(),
                    root: croot,
                    format: chunk_fmt,
                },
            )
            .unwrap();
        }
    }

    println!("Generated fixtures in {}", dir.display());
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: parity_bench <generate|bench|verify> <dir_or_file> [query]");
        std::process::exit(1);
    }

    match args[1].as_str() {
        "generate" => {
            generate_fixtures(Path::new(&args[2]));
        }
        "bench" => {
            let dir = Path::new(&args[2]);
            let query = args.get(3).map(|s| s.as_str()).unwrap_or("DiamondCore");
            let t0 = Instant::now();
            let mut ws = Workspace::new();
            let _root = ws.open_folder(dir).unwrap();
            let t_open = t0.elapsed();

            let t1 = Instant::now();
            let hits = ws.search(query, 1000);
            let t_search = t1.elapsed();

            // Also verify navigating to first hit
            if let Some(first) = hits.first() {
                let id = ws.navigate_to_hit(first).unwrap();
                let view = ws.node_view(id).unwrap();
                assert!(view.value_display.contains(query));
            }

            let total = t0.elapsed();
            println!(
                "RUST_BENCH: hits={} open_ms={:.2} search_ms={:.2} total_ms={:.2} peak_rss_kb={}",
                hits.len(),
                t_open.as_secs_f64() * 1000.0,
                t_search.as_secs_f64() * 1000.0,
                total.as_secs_f64() * 1000.0,
                peak_rss_kb()
            );
        }
        "verify" => {
            let path = Path::new(&args[2]);
            let doc = read_nbt_file(path).unwrap();
            println!(
                "RUST_VERIFY: file={} entries={} endian={:?} comp={:?} bedrock={:?}",
                path.display(),
                doc.root.len(),
                doc.format.endian,
                doc.format.compression,
                doc.format.bedrock_header
            );
        }
        other => {
            eprintln!("Unknown command: {other}");
            std::process::exit(1);
        }
    }
}
