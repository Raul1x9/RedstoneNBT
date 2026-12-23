use indexmap::IndexMap;
use rusty_leveldb::DB;
use tempfile::TempDir;

use redstone_nbt_core::bedrock_db::bedrock_db_options;
use redstone_nbt_core::clipboard::ClipboardEntry;
use redstone_nbt_core::codec::compression::{compress, decompress};
use redstone_nbt_core::codec::{
    read_nbt_bytes, read_nbt_file, write_nbt_bytes, write_nbt_file, write_uncompressed_nbt,
};
use redstone_nbt_core::region::{RegionFile, RegionKind};
use redstone_nbt_core::sort::TagSortMode;
use redstone_nbt_core::tag::{
    BedrockHeader, Compression, Endian, NbtDocument, NbtFormat, TagType, TagValue,
};
use redstone_nbt_core::tree::{NodeKind, Workspace};

fn build_all_tags_doc(format: NbtFormat) -> NbtDocument {
    let mut root = IndexMap::new();
    root.insert("byte_min".into(), TagValue::Byte(-128));
    root.insert("byte_max".into(), TagValue::Byte(127));
    root.insert("short_val".into(), TagValue::Short(-32000));
    root.insert("int_val".into(), TagValue::Int(1_234_567_890));
    root.insert("long_val".into(), TagValue::Long(-9_000_000_000_000));
    root.insert("float_val".into(), TagValue::Float(3.5));
    root.insert("double_val".into(), TagValue::Double(-123.456789));
    root.insert("byte_arr".into(), TagValue::ByteArray(vec![0, 1, -1, 127, -128]));
    root.insert(
        "string_unicode".into(),
        TagValue::String("§aRedstone NBT 🧱🔥 Minecraft 26.4.1".into()),
    );
    root.insert(
        "int_arr".into(),
        TagValue::IntArray(vec![i32::MIN, -1, 0, 1, i32::MAX]),
    );
    root.insert(
        "long_arr".into(),
        TagValue::LongArray(vec![i64::MIN, 0, i64::MAX]),
    );
    root.insert(
        "short_arr".into(),
        TagValue::ShortArray(vec![i16::MIN, 42, i16::MAX]),
    );
    root.insert(
        "int_list".into(),
        TagValue::List {
            element_type: TagType::Int,
            elements: vec![TagValue::Int(10), TagValue::Int(20), TagValue::Int(30)],
        },
    );
    root.insert(
        "empty_list".into(),
        TagValue::List {
            element_type: TagType::End,
            elements: vec![],
        },
    );

    let mut nested = IndexMap::new();
    nested.insert("LevelName".into(), TagValue::String("Survival World".into()));
    nested.insert("DataVersion".into(), TagValue::Int(4671));
    root.insert("Data".into(), TagValue::Compound(nested));

    NbtDocument {
        root_name: "TestRoot".into(),
        root,
        format,
    }
}

#[test]
fn roundtrip_all_tags_java_and_bedrock_and_compressions() {
    let cases = [
        NbtFormat {
            endian: Endian::Big,
            compression: Compression::None,
            bedrock_header: None,
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Big,
            compression: Compression::GZip,
            bedrock_header: None,
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Big,
            compression: Compression::Zlib,
            bedrock_header: None,
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Big,
            compression: Compression::Deflate,
            bedrock_header: None,
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Big,
            compression: Compression::Lz4Block,
            bedrock_header: None,
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Little,
            compression: Compression::None,
            bedrock_header: None,
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Little,
            compression: Compression::None,
            bedrock_header: Some(BedrockHeader { storage_version: 3 }),
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Little,
            compression: Compression::None,
            bedrock_header: Some(BedrockHeader { storage_version: 10 }),
            nameless_root: false,
        },
        NbtFormat {
            endian: Endian::Big,
            compression: Compression::None,
            bedrock_header: None,
            nameless_root: true,
        },
    ];

    for fmt in cases {
        let mut doc = build_all_tags_doc(fmt);
        if fmt.nameless_root {
            doc.root_name = String::new();
        }
        let bytes = write_nbt_bytes(&doc).expect("write_nbt_bytes failed");
        let parsed = read_nbt_bytes(&bytes).expect("read_nbt_bytes failed");

        assert_eq!(parsed.root_name, doc.root_name, "root_name mismatch for {fmt:?}");
        assert_eq!(parsed.root, doc.root, "root mismatch for {fmt:?}");
        assert_eq!(parsed.format.endian, fmt.endian, "endian mismatch for {fmt:?}");
        assert_eq!(
            parsed.format.bedrock_header, fmt.bedrock_header,
            "bedrock_header mismatch for {fmt:?}"
        );
        assert_eq!(
            parsed.format.nameless_root, fmt.nameless_root,
            "nameless_root mismatch for {fmt:?}"
        );
    }
}

#[test]
fn lz4_java_block_multiblock_and_checksum() {
    // > 64 KiB payload to test multi-block LZ4Block framing + raw fallback + xxHash32 verification.
    let mut data = Vec::with_capacity(200_000);
    for i in 0..50_000u32 {
        data.extend_from_slice(&i.to_le_bytes());
    }

    let compressed = compress(&data, Compression::Lz4Block).unwrap();
    assert_eq!(&compressed[..8], b"LZ4Block");
    let restored = decompress(&compressed, Compression::Lz4Block).unwrap();
    assert_eq!(restored, data);

    // Corrupt a payload byte -> must fail checksum validation
    let mut corrupted = compressed.clone();
    corrupted[25] ^= 0xFF;
    assert!(decompress(&corrupted, Compression::Lz4Block).is_err());
}

#[test]
fn iterative_parser_handles_1000_deep_nesting_without_stack_overflow() {
    let mut current = TagValue::String("bottom".into());
    for i in 0..1000 {
        let mut m = IndexMap::new();
        m.insert(format!("lvl_{i}"), current);
        current = TagValue::Compound(m);
    }
    let mut root = IndexMap::new();
    root.insert("deep".into(), current);
    let doc = NbtDocument {
        root_name: String::new(),
        root,
        format: NbtFormat {
            endian: Endian::Big,
            compression: Compression::None,
            bedrock_header: None,
            nameless_root: false,
        },
    };
    let bytes = write_nbt_bytes(&doc).unwrap();
    let parsed = read_nbt_bytes(&bytes).unwrap();
    assert_eq!(parsed.root, doc.root);
}

#[test]
fn region_file_zlib_gzip_uncompressed_lz4_and_delete() {
    let tmp = TempDir::new().unwrap();
    let mca_path = tmp.path().join("r.0.0.mca");
    let mut rf = RegionFile::create(&mca_path, RegionKind::Standard).unwrap();

    let schemes = [
        (0, 0, Compression::GZip),
        (1, 2, Compression::Zlib),
        (3, 4, Compression::None),
        (5, 6, Compression::Lz4Block),
    ];

    for (x, z, comp) in schemes {
        let doc = build_all_tags_doc(NbtFormat {
            endian: Endian::Big,
            compression: comp,
            bedrock_header: None,
            nameless_root: false,
        });
        rf.write_chunk(x, z, &doc).unwrap();
    }

    // Reopen fresh and verify all 4 chunks with their exact compression schemes
    let rf2 = RegionFile::open(&mca_path, RegionKind::Standard).unwrap();
    assert_eq!(rf2.present_chunks(), vec![(0, 0), (1, 2), (3, 4), (5, 6)]);

    for (x, z, comp) in schemes {
        let read_doc = rf2.read_chunk(x, z).unwrap().expect("chunk should exist");
        assert_eq!(read_doc.format.compression, comp);
        assert_eq!(
            read_doc.root.get("int_val"),
            Some(&TagValue::Int(1_234_567_890))
        );
    }

    // Delete chunk (1, 2)
    let mut rf3 = RegionFile::open(&mca_path, RegionKind::Standard).unwrap();
    rf3.delete_chunk(1, 2).unwrap();
    assert!(!rf3.has_chunk(1, 2));
    assert_eq!(rf3.present_chunks(), vec![(0, 0), (3, 4), (5, 6)]);
}

#[test]
fn bedrock_leveldb_read_edit_and_save_roundtrip() {
    let tmp = TempDir::new().unwrap();
    let db_dir = tmp.path().join("db");

    // Seed a real Bedrock LevelDB using Mojang's ZlibRaw compression (type 4)
    {
        let mut db = DB::open(&db_dir, bedrock_db_options(true)).unwrap();

        let mut player = IndexMap::new();
        player.insert("DimensionId".into(), TagValue::Int(0));
        player.insert("PlayerLevel".into(), TagValue::Int(42));
        let player_doc = NbtDocument {
            root_name: String::new(),
            root: player,
            format: NbtFormat {
                endian: Endian::Little,
                compression: Compression::None,
                bedrock_header: None,
                nameless_root: false,
            },
        };
        let player_bytes = write_uncompressed_nbt(&player_doc).unwrap();
        db.put(b"~local_player", &player_bytes).unwrap();

        // Multi-compound chunk BlockEntities (chunk [2, -3] Overworld tag 49)
        let mut chunk_key = Vec::new();
        chunk_key.extend_from_slice(&2i32.to_le_bytes());
        chunk_key.extend_from_slice(&(-3i32).to_le_bytes());
        chunk_key.push(49u8);

        let mut be1 = IndexMap::new();
        be1.insert("id".into(), TagValue::String("Chest".into()));
        let mut be2 = IndexMap::new();
        be2.insert("id".into(), TagValue::String("Sign".into()));

        let mut multi_bytes = write_uncompressed_nbt(&NbtDocument {
            root_name: String::new(),
            root: be1,
            format: player_doc.format,
        })
        .unwrap();
        multi_bytes.extend_from_slice(
            &write_uncompressed_nbt(&NbtDocument {
                root_name: String::new(),
                root: be2,
                format: player_doc.format,
            })
            .unwrap(),
        );
        db.put(&chunk_key, &multi_bytes).unwrap();
        db.flush().unwrap();
    }

    // Open Bedrock world folder via Workspace
    let mut ws = Workspace::new();
    let root_id = ws.open_folder(tmp.path()).unwrap();
    let db_node = ws
        .children(root_id)
        .iter()
        .copied()
        .find(|&id| ws.node_view(id).unwrap().kind == NodeKind::BedrockDb)
        .expect("BedrockDb node should be detected");

    ws.expand_node(db_node).unwrap();
    assert_eq!(ws.children(db_node).len(), 2);

    // Find ~local_player, expand, edit PlayerLevel -> 99, save
    let player_node = ws
        .children(db_node)
        .iter()
        .copied()
        .find(|&id| ws.node_view(id).unwrap().full_display == "~local_player")
        .unwrap();
    ws.expand_node(player_node).unwrap();

    let level_tag = ws
        .children(player_node)
        .iter()
        .copied()
        .find(|&id| ws.node_view(id).unwrap().tag_prefix == "PlayerLevel: ")
        .unwrap();
    ws.edit_scalar(level_tag, "99").unwrap();
    assert!(ws.has_unsaved_changes());

    let saved = ws.save_all().unwrap();
    assert!(saved >= 1);
    assert!(!ws.has_unsaved_changes());

    // Reopen fresh Workspace and verify LevelDB persisted 99
    let mut ws2 = Workspace::new();
    let r2 = ws2.open_folder(&db_dir).unwrap();
    let p2 = ws2
        .children(r2)
        .iter()
        .copied()
        .find(|&id| ws2.node_view(id).unwrap().full_display == "~local_player")
        .unwrap();
    ws2.expand_node(p2).unwrap();
    let l2 = ws2
        .children(p2)
        .iter()
        .copied()
        .find(|&id| ws2.node_view(id).unwrap().tag_prefix == "PlayerLevel: ")
        .unwrap();
    assert_eq!(ws2.node_view(l2).unwrap().value_display, "99");
}

#[test]
fn workspace_sorting_editing_clipboard_and_streaming_search() {
    let tmp = TempDir::new().unwrap();
    let world_dir = tmp.path().join("MyWorld");
    let region_dir = world_dir.join("region");
    std::fs::create_dir_all(&region_dir).unwrap();

    // Write a Bedrock-header level.dat
    let level_path = world_dir.join("level.dat");
    let mut root = IndexMap::new();
    root.insert("Section 10".into(), TagValue::Int(10));
    root.insert("Section 2".into(), TagValue::Int(2));
    root.insert("MyArray".into(), TagValue::ByteArray(vec![1, 2, 3]));
    root.insert(
        "MyList".into(),
        TagValue::List {
            element_type: TagType::String,
            elements: vec![
                TagValue::String("first".into()),
                TagValue::String("second".into()),
            ],
        },
    );
    let mut sub = IndexMap::new();
    sub.insert("SecretKey".into(), TagValue::String("NeedleInLevelDat".into()));
    root.insert("ZCompound".into(), TagValue::Compound(sub));
    write_nbt_file(
        &level_path,
        &NbtDocument {
            root_name: String::new(),
            root,
            format: NbtFormat {
                endian: Endian::Little,
                compression: Compression::None,
                bedrock_header: Some(BedrockHeader { storage_version: 10 }),
                nameless_root: false,
            },
        },
    )
    .unwrap();

    // Write a region file with a hidden chunk match
    let mca_path = region_dir.join("r.0.0.mca");
    let mut rf = RegionFile::create(&mca_path, RegionKind::Standard).unwrap();
    let mut chunk_root = IndexMap::new();
    chunk_root.insert("Status".into(), TagValue::String("minecraft:full".into()));
    chunk_root.insert("TreasureTag".into(), TagValue::String("HiddenDiamond".into()));
    rf.write_chunk(
        7,
        9,
        &NbtDocument {
            root_name: String::new(),
            root: chunk_root,
            format: NbtFormat {
                endian: Endian::Big,
                compression: Compression::Zlib,
                bedrock_header: None,
                nameless_root: false,
            },
        },
    )
    .unwrap();

    let mut ws = Workspace::new();
    let world_id = ws.open_folder(&world_dir).unwrap();

    // Streaming search finds HiddenDiamond WITHOUT expanding region/ or r.0.0.mca in arena!
    let hits = ws.search("hiddendiamond", 100);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].display_path.contains("Chunk [7, 9]"));

    // Navigate lazily expands only the exact hit chain
    let found_id = ws.navigate_to_hit(&hits[0]).unwrap();
    assert_eq!(ws.node_view(found_id).unwrap().value_display, "HiddenDiamond");

    // Open level.dat directly to test 4 sort modes + capabilities + clipboard + save
    let level_id = ws.open_file(&level_path).unwrap();

    // Default: ContainersFirst -> ZCompound (Compound), MyList (List), Section 2 (Scalar), Section 10 (Scalar), MyArray (Array)
    let names_cf: Vec<String> = ws
        .children(level_id)
        .iter()
        .map(|&c| ws.node_view(c).unwrap().tag_prefix)
        .collect();
    assert_eq!(
        names_cf,
        vec![
            "ZCompound: ",
            "MyList: ",
            "Section 2: ",
            "Section 10: ",
            "MyArray: "
        ]
    );

    // Switch to FileOrder (should preserve original insertion order!)
    ws.set_sort_mode(TagSortMode::FileOrder);
    let names_fo: Vec<String> = ws
        .children(level_id)
        .iter()
        .map(|&c| ws.node_view(c).unwrap().tag_prefix)
        .collect();
    assert_eq!(
        names_fo,
        vec![
            "Section 10: ",
            "Section 2: ",
            "MyArray: ",
            "MyList: ",
            "ZCompound: "
        ]
    );

    // Typed list capabilities: MyList only accepts TAG_STRING!
    let list_id = ws.children(level_id)[3];
    let list_caps = ws.capabilities(Some(list_id));
    assert!(list_caps.can_add(TagType::String));
    assert!(!list_caps.can_add(TagType::Int));

    // Reorder list items
    let first_item = ws.children(list_id)[0];
    let second_item = ws.children(list_id)[1];
    ws.move_list_item(second_item, -1).unwrap();
    assert_eq!(ws.children(list_id), &[second_item, first_item]);

    // Array edit with hex
    let arr_id = ws.children(level_id)[2];
    ws.edit_array(arr_id, "0xFF, -1, 42").unwrap();
    assert_eq!(ws.node_view(arr_id).unwrap().value_display, "3 bytes");

    // Copy + Paste with deduplication & clipboard binary roundtrip
    let sec2_id = ws.children(level_id)[1];
    let clip = ws.copy_node(sec2_id).unwrap();
    let clip_bytes = clip.to_bytes().unwrap();
    let clip_rt = ClipboardEntry::from_bytes(&clip_bytes).unwrap();
    assert_eq!(clip_rt, clip);

    let pasted_id = ws.paste_into(Some(level_id)).unwrap();
    assert_eq!(
        ws.node_view(pasted_id).unwrap().tag_prefix,
        "Section 2 (Copy 1): "
    );

    // Save level.dat and verify Bedrock 8-byte header was preserved with updated payload length!
    ws.save_all().unwrap();
    let raw_saved = std::fs::read(&level_path).unwrap();
    assert_eq!(i32::from_le_bytes(raw_saved[0..4].try_into().unwrap()), 10);
    assert_eq!(
        i32::from_le_bytes(raw_saved[4..8].try_into().unwrap()) as usize,
        raw_saved.len() - 8
    );
    let reloaded = read_nbt_file(&level_path).unwrap();
    assert!(reloaded.root.contains_key("Section 2 (Copy 1)"));
    assert_eq!(
        reloaded.format.bedrock_header,
        Some(BedrockHeader { storage_version: 10 })
    );

    // Cleanup world root
    ws.close_root(world_id).unwrap();
}

#[test]
fn audit_regression_tests_unloaded_rename_refresh_mcc_lz4_oom_and_uri() {
    use redstone_nbt_core::tree::normalize_cli_path;

    let tmp = TempDir::new().unwrap();

    // 1. Regression: Renaming an UNLOADED NbtFile inside a directory must NOT wipe its tags on save!
    let world = tmp.path().join("WorldAudit");
    std::fs::create_dir_all(&world).unwrap();
    let dat_path = world.join("data.dat");
    let mut m = IndexMap::new();
    m.insert("KeepMe".into(), TagValue::Int(777));
    write_nbt_file(
        &dat_path,
        &NbtDocument {
            root_name: "OldRoot".into(),
            root: m,
            format: NbtFormat::default(),
        },
    )
    .unwrap();

    let mut ws = Workspace::new();
    let dir_id = ws.open_folder(&world).unwrap();
    let file_id = ws.children(dir_id)[0];
    // Rename root BEFORE expanding file_id
    ws.rename_node(file_id, "NewRoot").unwrap();
    ws.save_all().unwrap();
    let reloaded = read_nbt_file(&dat_path).unwrap();
    assert_eq!(reloaded.root_name, "NewRoot");
    assert_eq!(reloaded.root.get("KeepMe"), Some(&TagValue::Int(777)));

    // 2. Regression: Pressing F5 (refresh_node) on a nested Tag must refresh owning file, not wipe tag!
    let mut nested = IndexMap::new();
    nested.insert("Child".into(), TagValue::String("alive".into()));
    let comp_id = ws
        .create_tag(file_id, Some("Sub".into()), TagValue::Compound(nested))
        .unwrap();
    ws.save_all().unwrap();
    let refreshed_root = ws.refresh_node(comp_id).unwrap();
    assert_eq!(refreshed_root, file_id);
    assert!(ws
        .children(file_id)
        .iter()
        .any(|&c| ws.node_view(c).unwrap().tag_prefix == "Sub: "));

    // 3. Regression: External .mcc overflow chunk (> 1 MiB incompressible payload) + delete cleans up .mcc
    let mca_path = tmp.path().join("r.1.-2.mca");
    let mut rf = RegionFile::create(&mca_path, RegionKind::Standard).unwrap();
    // Create ~1.1 MiB pseudo-random byte array that won't compress below 1 MiB
    let mut big_bytes = Vec::with_capacity(1_150_000);
    let mut state: u64 = 0x1234_5678_9ABC_DEF0;
    for _ in 0..1_150_000 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        big_bytes.push((state >> 32) as i8);
    }
    let mut big_root = IndexMap::new();
    big_root.insert("HugePayload".into(), TagValue::ByteArray(big_bytes.clone()));
    rf.write_chunk(
        4,
        5,
        &NbtDocument {
            root_name: String::new(),
            root: big_root,
            format: NbtFormat {
                endian: Endian::Big,
                compression: Compression::None,
                bedrock_header: None,
                nameless_root: false,
            },
        },
    )
    .unwrap();
    // World coords for r.1.-2.mca chunk (4, 5) => wx = 1*32 + 4 = 36, wz = -2*32 + 5 = -59
    let mcc_path = tmp.path().join("c.36.-59.mcc");
    assert!(mcc_path.exists(), "Expected external overflow file c.36.-59.mcc");
    let rf_read = RegionFile::open(&mca_path, RegionKind::Standard).unwrap();
    let read_big = rf_read.read_chunk(4, 5).unwrap().unwrap();
    assert_eq!(
        read_big.root.get("HugePayload"),
        Some(&TagValue::ByteArray(big_bytes))
    );
    let mut rf_del = RegionFile::open(&mca_path, RegionKind::Standard).unwrap();
    rf_del.delete_chunk(4, 5).unwrap();
    assert!(!mcc_path.exists(), "Deleting chunk should remove external .mcc file");

    // 4. Regression: Corrupted LZ4Block claiming 4 GiB decompressed_len must return Err, not OOM!
    let mut malicious_lz4 = Vec::new();
    malicious_lz4.extend_from_slice(b"LZ4Block");
    malicious_lz4.push(0x26);
    malicious_lz4.extend_from_slice(&4u32.to_le_bytes()); // compressed_len = 4
    malicious_lz4.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // decompressed_len = 4 GiB
    malicious_lz4.extend_from_slice(&0u32.to_le_bytes());
    malicious_lz4.extend_from_slice(&[0, 0, 0, 0]);
    assert!(decompress(&malicious_lz4, Compression::Lz4Block).is_err());

    // 5. Regression: CLI path URI percent-decoding & shared helpers
    let decoded = normalize_cli_path("\"file:///home/raul/My%20World/level.dat\"");
    assert_eq!(decoded.to_string_lossy(), "/home/raul/My World/level.dat");

    assert!(ws
        .node_format_summary(file_id)
        .unwrap()
        .contains("Java Big-Endian"));
    let created = ws
        .create_tag_from_inputs(file_id, TagType::Float, Some("Speed"), "1.25", TagType::End)
        .unwrap();
    assert_eq!(ws.node_view(created).unwrap().value_display, "1.25");
    ws.expand_all(Some(file_id), 5).unwrap();
    ws.collapse_all(Some(file_id)).unwrap();
}
