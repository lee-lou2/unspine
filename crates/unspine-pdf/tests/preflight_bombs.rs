use lopdf::{Dictionary, Object, Stream, dictionary};
use std::time::Instant;
use unspine_pdf::inspect::count_pdf_pages_mem;
use unspine_pdf::{preflight_pdf_safety_mem, run_preflight_worker_stdin_or_path};

fn build_raw_pdf_with_objects(objs: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let max_obj = objs.iter().map(|(n, _)| *n).max().unwrap_or(0);
    let mut offsets = vec![0usize; (max_obj + 1) as usize];
    for (n, body) in objs {
        offsets[*n as usize] = out.len();
        out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref_pos = out.len();
    let top = max_obj + 1;
    out.extend_from_slice(format!("xref\n0 {top}\n0000000000 65535 f \n").as_bytes());
    for n in 1..top {
        let off = offsets[n as usize];
        if off > 0 {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        } else {
            out.extend_from_slice(b"0000000000 65535 f \n");
        }
    }
    out.extend_from_slice(
        format!("trailer\n<</Size {top}/Root 1 0 R>>\nstartxref\n{xref_pos}\n%%EOF\n").as_bytes(),
    );
    out
}

fn build_valid_single_page_pdf() -> Vec<u8> {
    let mut doc = lopdf::Document::with_version("1.4");
    let pages_id = doc.new_object_id();
    let mut stream = Stream::new(dictionary! {}, b"BT /F1 12 Tf (Valid) Tj ET\n".to_vec());
    let _ = stream.compress();
    let content_id = doc.add_object(stream);
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.0.into(), 0.0.into(), 612.0.into(), 792.0.into()],
        "Contents" => content_id,
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => 1i64,
            "Kids" => vec![page_id.into()],
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    let mut out = Vec::new();
    doc.save_to(&mut out).expect("save valid pdf");
    out
}

#[test]
fn rejects_two_objstm_8m_array_bomb_fast() {
    let mut raw_8m = Vec::with_capacity(8 + 8_000_000 * 2);
    raw_8m.extend_from_slice(b"1000 0 [");
    for _ in 0..8_000_000 {
        raw_8m.extend_from_slice(b"0 ");
    }
    raw_8m.push(b']');
    let mut s0 = Stream::new(Dictionary::new(), raw_8m);
    s0.compress().expect("compress bomb objstm");

    let mut objs = vec![
        (1, b"<</Type/Catalog/Pages 2 0 R>>".to_vec()),
        (2, b"<</Type/Pages/Count 1/Kids[3 0 R]>>".to_vec()),
        (
            3,
            b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]>>".to_vec(),
        ),
    ];
    for i in 0..2u32 {
        let mut body = format!(
            "<</Type/ObjStm/N 1/First 7/Filter/FlateDecode/Length {}>>\nstream\n",
            s0.content.len()
        )
        .into_bytes();
        body.extend_from_slice(&s0.content);
        body.extend_from_slice(b"\nendstream");
        objs.push((4 + i, body));
    }
    let bomb_pdf = build_raw_pdf_with_objects(&objs);
    assert!(
        bomb_pdf.len() < 128 * 1024,
        "expected tiny compressed bomb, got {} bytes",
        bomb_pdf.len()
    );

    let t0 = Instant::now();
    let err =
        preflight_pdf_safety_mem(&bomb_pdf).expect_err("2-ObjStm 8M-element bomb must be rejected");
    assert!(
        t0.elapsed().as_secs_f64() < 5.0,
        "bomb rejection took too long: {:?}",
        t0.elapsed()
    );
    assert!(
        err.to_string().contains("pdf_safety_rejected:"),
        "unexpected err: {err}"
    );
    let err_cnt =
        count_pdf_pages_mem(&bomb_pdf).expect_err("count_pdf_pages_mem must reject 2-ObjStm bomb");
    assert!(err_cnt.to_string().contains("pdf_safety_rejected:"));
}

#[test]
fn rejects_document_wide_objstm_total_exceeding_16mib() {
    let mut raw_10m = Vec::with_capacity(9 + 10 * 1024 * 1024);
    raw_10m.extend_from_slice(b"2000 0 (");
    raw_10m.resize(8 + 10 * 1024 * 1024, b'a');
    raw_10m.push(b')');
    let mut sc = Stream::new(Dictionary::new(), raw_10m);
    sc.compress().expect("compress padded objstm");

    let mut cap_objs = vec![
        (1, b"<</Type/Catalog/Pages 2 0 R>>".to_vec()),
        (2, b"<</Type/Pages/Count 1/Kids[3 0 R]>>".to_vec()),
        (
            3,
            b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]>>".to_vec(),
        ),
    ];
    for i in 0..2u32 {
        let mut body = format!(
            "<</Type/ObjStm/N 1/First 7/Filter/FlateDecode/Length {}>>\nstream\n",
            sc.content.len()
        )
        .into_bytes();
        body.extend_from_slice(&sc.content);
        body.extend_from_slice(b"\nendstream");
        cap_objs.push((4 + i, body));
    }
    let cap_pdf = build_raw_pdf_with_objects(&cap_objs);
    let cap_err = preflight_pdf_safety_mem(&cap_pdf)
        .expect_err("20 MiB total ObjStm payload must exceed 16 MiB document cap");
    assert!(
        cap_err.to_string().contains("ObjStm total exceeds"),
        "unexpected cap err: {cap_err}"
    );
}

#[test]
fn rejects_uncompressed_24mb_array_bomb_and_worker_checks_disk_and_valid() {
    let mut raw_bomb = Vec::with_capacity(24 * 1024 * 1024 + 512);
    raw_bomb.extend_from_slice(b"%PDF-1.7\n1 0 obj\n<</Type/Catalog/Pages 2 0 R>>\nendobj\n");
    raw_bomb.extend_from_slice(b"2 0 obj\n<</Type/Pages/Count 1/Kids[3 0 R]>>\nendobj\n");
    raw_bomb.extend_from_slice(
        b"3 0 obj\n<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]>>\nendobj\n4 0 obj\n[",
    );
    for _ in 0..12_000_000 {
        raw_bomb.extend_from_slice(b"0 ");
    }
    raw_bomb.extend_from_slice(b"]\nendobj\ntrailer\n<</Root 1 0 R>>\n%%EOF\n");

    let t0 = Instant::now();
    let arr_err = preflight_pdf_safety_mem(&raw_bomb)
        .expect_err("uncompressed 24 MB array bomb must be rejected");
    assert!(
        t0.elapsed().as_secs_f64() < 2.0,
        "uncompressed bomb rejection took too long: {:?}",
        t0.elapsed()
    );
    assert!(
        arr_err.to_string().contains("pdf_safety_rejected:")
            && arr_err.to_string().contains("array exceeds"),
        "unexpected err: {arr_err}"
    );

    let bomb_tmp = tempfile::NamedTempFile::new().expect("bomb tmp");
    std::fs::write(bomb_tmp.path(), &raw_bomb).expect("write bomb");
    let worker_err = run_preflight_worker_stdin_or_path(bomb_tmp.path()).unwrap_err();
    assert!(worker_err.to_string().contains("pdf_safety_rejected:"));

    let ok_pdf = build_valid_single_page_pdf();
    let ok_tmp = tempfile::NamedTempFile::new().expect("ok tmp");
    std::fs::write(ok_tmp.path(), &ok_pdf).expect("write ok");
    assert_eq!(
        run_preflight_worker_stdin_or_path(ok_tmp.path()).unwrap(),
        1
    );
}
