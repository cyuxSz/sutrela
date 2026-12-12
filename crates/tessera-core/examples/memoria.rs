//! Memoria del documento vivo: `cargo run --release -p tessera-core --example memoria`
//!
//! Cuenta los bytes reservados en el heap (asignador contador) al construir 10 000 bloques en la
//! vista de intercambio y en Loro, y tras 1000 ediciones. Presupuesto del modelo: ≤ 20 MB.
#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use tessera_core::DocStore;
use tessera_model::{Block, BlockKind, Document};

struct Contador;
static ACTUAL: AtomicUsize = AtomicUsize::new(0);
static PICO: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Contador {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            let n = ACTUAL.fetch_add(l.size(), Ordering::Relaxed) + l.size();
            PICO.fetch_max(n, Ordering::Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        ACTUAL.fetch_sub(l.size(), Ordering::Relaxed);
    }
}

#[global_allocator]
static A: Contador = Contador;

fn mb(b: usize) -> f64 {
    b as f64 / 1_048_576.0
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000);
    let base = ACTUAL.load(Ordering::Relaxed);
    let mut doc = Document::new();
    for i in 0..n {
        if i % 25 == 0 {
            doc.blocks.push(Block::new(
                BlockKind::Heading { level: 2 },
                format!("Sección {}", i / 25 + 1),
            ));
        }
        doc.blocks.push(Block::new(
            BlockKind::Paragraph,
            format!("Párrafo {i}: la suite Tessera guarda documentos como Markdown con bloques. Este texto de relleno simula apuntes de estudio con énfasis, código y enlaces."),
        ));
    }
    let vista = ACTUAL.load(Ordering::Relaxed) - base;
    let t = std::time::Instant::now();
    let mut s = DocStore::from_document(&doc).unwrap();
    let cargar_ms = t.elapsed().as_secs_f64() * 1000.0;
    let ids: Vec<_> = doc.blocks.iter().map(|b| b.id).collect();
    drop(doc);
    let solo_loro = ACTUAL.load(Ordering::Relaxed) - base;
    let t = std::time::Instant::now();
    for k in 0..1000 {
        s.insert_text(ids[(k * 7) % ids.len()], 5, "x").unwrap();
    }
    let editar_us = t.elapsed().as_secs_f64() * 1e6 / 1000.0;
    let tras_editar = ACTUAL.load(Ordering::Relaxed) - base;
    let t = std::time::Instant::now();
    let d2 = s.to_document().unwrap();
    let leer_ms = t.elapsed().as_secs_f64() * 1000.0;
    let bytes = s.snapshot().unwrap();
    let snap = bytes.len();
    let n_bloques = d2.blocks.len();
    drop(s);
    drop(d2);
    let antes = ACTUAL.load(Ordering::Relaxed);
    let t = std::time::Instant::now();
    let r = DocStore::from_snapshot(tessera_model::DocId::new(), &bytes).unwrap();
    let importar_ms = t.elapsed().as_secs_f64() * 1000.0;
    let importado = ACTUAL.load(Ordering::Relaxed) - antes;
    let t = std::time::Instant::now();
    let d3 = r.to_document().unwrap();
    let leer2_ms = t.elapsed().as_secs_f64() * 1000.0;
    let tras_leer = ACTUAL.load(Ordering::Relaxed) - antes;
    let mut r = r;
    r.insert_text(ids[10], 0, "y").unwrap();
    let tras_editar2 = ACTUAL.load(Ordering::Relaxed) - antes;
    eprintln!(
        "{{\"desde_instantanea_mb\": {:.1}, \"importar_ms\": {importar_ms:.0}, \"tras_to_document_mb\": {:.1} (incluye la vista {} bloques), \"tras_editar_mb\": {:.1}, \"leer_ms\": {leer2_ms:.0}}}",
        mb(importado),
        mb(tras_leer),
        d3.blocks.len(),
        mb(tras_editar2)
    );
    println!(
        "{{\"bloques\": {}, \"vista_mb\": {:.1}, \"loro_mb\": {:.1}, \"loro_tras_1000_ediciones_mb\": {:.1}, \"pico_mb\": {:.1}, \"cargar_ms\": {cargar_ms:.0}, \"editar_us_por_op\": {editar_us:.1}, \"to_document_ms\": {leer_ms:.0}, \"instantanea_kb\": {}}}",
        n_bloques,
        mb(vista),
        mb(solo_loro),
        mb(tras_editar),
        mb(PICO.load(Ordering::Relaxed) - base),
        snap / 1024
    );
}
