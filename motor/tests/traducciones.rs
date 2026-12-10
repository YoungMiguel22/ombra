//! Cada `tr(idioma, "català", "castellano", "English")` del código tiene que
//! estar también en galego, euskara, français y português (`traducciones.rs`).

use std::path::{Path, PathBuf};

/// Lee un literal de cadena de Rust que empieza en `s` (en la comilla).
/// Devuelve el texto y lo que queda después.
fn literal(s: &str) -> Option<(String, &str)> {
    let mut it = s.strip_prefix('"')?.char_indices().peekable();
    let cuerpo = &s[1..];
    let mut texto = String::new();
    while let Some((i, c)) = it.next() {
        match c {
            '"' => return Some((texto, &cuerpo[i + 1..])),
            '\\' => match it.next()?.1 {
                'n' => texto.push('\n'),
                't' => texto.push('\t'),
                '0' => texto.push('\0'),
                '"' => texto.push('"'),
                '\'' => texto.push('\''),
                '\\' => texto.push('\\'),
                'x' => {
                    let h: String = [it.next()?.1, it.next()?.1].iter().collect();
                    texto.push(u8::from_str_radix(&h, 16).ok()? as char);
                }
                // fin de línea escapado: se salta el espacio del principio de la siguiente
                '\n' => {
                    while it.peek().is_some_and(|(_, c)| c.is_whitespace()) {
                        it.next();
                    }
                }
                _ => return None,
            },
            c => texto.push(c),
        }
    }
    None
}

/// Los textos en castellano (el tercer argumento) de las llamadas a `tr(` de un archivo.
fn textos_en_castellano(codigo: &str) -> Vec<String> {
    // sin comentarios (`//`, `///`, `//!`)
    let sin_comentarios: String =
        codigo.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| [l, "\n"]).collect();
    let mut v = Vec::new();
    let mut resto = sin_comentarios.as_str();
    while let Some(i) = resto.find("tr(") {
        let antes = resto[..i].chars().last();
        resto = &resto[i + 3..];
        // `tr(` suelto (no `str(`, `attr(`…) y no la definición `fn tr(`
        if antes.is_some_and(|c| c.is_alphanumeric() || c == '_') || resto.trim_start().starts_with("idioma: &str") {
            continue;
        }
        // primer argumento: hasta la primera coma
        let Some(coma) = resto.find(',') else { break };
        let mut s = resto[coma + 1..].trim_start();
        let mut args = Vec::new();
        for _ in 0..3 {
            let Some((texto, despues)) = literal(s) else { break };
            args.push(texto);
            s = despues.trim_start().trim_start_matches(',').trim_start();
        }
        assert_eq!(args.len(), 3, "no se entiende una llamada a tr(: {}", &resto[..resto.len().min(120)]);
        v.push(args.swap_remove(1));
    }
    v
}

fn archivos_rs(dir: &Path, v: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            archivos_rs(&p, v);
        } else if p.extension().is_some_and(|x| x == "rs") {
            v.push(p);
        }
    }
}

#[test]
fn todos_los_textos_estan_traducidos() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut archivos = Vec::new();
    archivos_rs(&raiz.join("motor/src"), &mut archivos);
    archivos_rs(&raiz.join("src-tauri/src"), &mut archivos);
    let mut faltan = Vec::new();
    let mut total = 0;
    for a in archivos {
        for es in textos_en_castellano(&std::fs::read_to_string(&a).unwrap()) {
            total += 1;
            if !ombra_motor::traducciones::traducido(&es) {
                faltan.push(format!("{}: {es:?}", a.display()));
            }
        }
    }
    assert!(total > 40, "solo se han encontrado {total} textos");
    assert!(faltan.is_empty(), "faltan traducciones en traducciones.rs:\n{}", faltan.join("\n"));
}

#[test]
fn tr_elige_el_idioma() {
    use ombra_motor::tr;
    let t = |i| tr(i, "Cancel·lat", "Cancelado", "Cancelled");
    assert_eq!(t("ca"), "Cancel·lat");
    assert_eq!(t("es-ES"), "Cancelado");
    assert_eq!(t("en"), "Cancelled");
    assert_eq!(t("eu"), "Utzita");
    assert_eq!(t("fr_FR.UTF-8"), "Annulé");
    assert_eq!(t("gl"), "Cancelado");
    assert_eq!(t("pt"), "Cancelado");
    assert_eq!(t("de"), "Cancelled");
    assert_eq!(tr("fr", "a", "texto sin traducir", "untranslated"), "untranslated");
    assert_eq!(tr("gl", "a", "texto sin traducir", "untranslated"), "texto sin traducir");
}
