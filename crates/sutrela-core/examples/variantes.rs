//! Compara esquemas de Loro por memoria: `cargo run --release -p sutrela-core --example variantes`
#![allow(unsafe_code)]

use loro::{LoroDoc, LoroList, LoroMap, LoroMovableList, LoroText};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Contador;
static ACTUAL: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Contador {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            ACTUAL.fetch_add(l.size(), Ordering::Relaxed);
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

const N: usize = 10_000;
fn texto(i: usize) -> String {
    format!(
        "Párrafo {i}: la suite Sutrela guarda documentos como Markdown con bloques. Este texto de relleno simula apuntes de estudio con énfasis, código y enlaces."
    )
}

fn medir(nombre: &str, f: impl FnOnce() -> LoroDoc) {
    let base = ACTUAL.load(Ordering::Relaxed);
    let doc = f();
    doc.commit();
    doc.compact_change_store();
    doc.free_diff_calculator();
    doc.free_history_cache();
    let mb = (ACTUAL.load(Ordering::Relaxed) - base) as f64 / 1_048_576.0;
    println!("{nombre:<55} {mb:>6.1} MB");
    drop(doc);
}

fn main() {
    medir("A árbol + mapa + LoroText por bloque (actual)", || {
        let d = LoroDoc::new();
        let t = d.get_tree("b");
        t.enable_fractional_index(0);
        for i in 0..N {
            let n = t.create(None::<loro::TreeID>).unwrap();
            let m = t.get_meta(n).unwrap();
            m.insert("id", "0190f2a4-aaaa-7bbb-8ccc-000000000000")
                .unwrap();
            m.insert("kind", "{\"type\":\"paragraph\"}").unwrap();
            m.insert_container("text", LoroText::new())
                .unwrap()
                .insert(0, &texto(i))
                .unwrap();
        }
        d
    });
    medir("B árbol + mapa, texto como valor (sin LoroText)", || {
        let d = LoroDoc::new();
        let t = d.get_tree("b");
        t.enable_fractional_index(0);
        for i in 0..N {
            let n = t.create(None::<loro::TreeID>).unwrap();
            let m = t.get_meta(n).unwrap();
            m.insert("id", "0190f2a4-aaaa-7bbb-8ccc-000000000000")
                .unwrap();
            m.insert("kind", "{\"type\":\"paragraph\"}").unwrap();
            m.insert("text", texto(i)).unwrap();
        }
        d
    });
    medir("C lista movible de mapas + LoroText (sin árbol)", || {
        let d = LoroDoc::new();
        let l = d.get_movable_list("b");
        for i in 0..N {
            let m = l.push_container(LoroMap::new()).unwrap();
            m.insert("kind", "{\"type\":\"paragraph\"}").unwrap();
            m.insert_container("text", LoroText::new())
                .unwrap()
                .insert(0, &texto(i))
                .unwrap();
        }
        d
    });
    medir(
        "D lista movible de LoroText (tipo en un mapa aparte)",
        || {
            let d = LoroDoc::new();
            let l: LoroMovableList = d.get_movable_list("b");
            for i in 0..N {
                l.push_container(LoroText::new())
                    .unwrap()
                    .insert(0, &texto(i))
                    .unwrap();
            }
            d
        },
    );
    medir("E un solo LoroText + lista de longitudes de bloque", || {
        let d = LoroDoc::new();
        let t = d.get_text("t");
        let l: LoroList = d.get_list("b");
        let mut pos = 0;
        for i in 0..N {
            let s = texto(i);
            t.insert(pos, &s).unwrap();
            pos += s.chars().count();
            l.push(s.chars().count() as i64).unwrap();
        }
        d
    });
    medir(
        "F árbol con id+tipo, sin texto (coste de la estructura)",
        || {
            let d = LoroDoc::new();
            let t = d.get_tree("b");
            t.enable_fractional_index(0);
            for _ in 0..N {
                let n = t.create(None::<loro::TreeID>).unwrap();
                let m = t.get_meta(n).unwrap();
                m.insert("kind", "{\"type\":\"paragraph\"}").unwrap();
            }
            d
        },
    );
}
