//! Muestra de lectura del borrador activo. Los rangos proyectados no son offsets del Markdown.
use sutrela_app::tramos::{Region, proyectar};

pub(super) fn muestra(markdown: &str) -> String {
    let mapa = proyectar(&sutrela_md::parse(markdown).doc);
    let detalle = match mapa.regiones.first() {
        Some(Region::Texto { texto, lineas, .. }) => {
            let linea: String = texto.chars().take(120).take_while(|&c| c != '\n').collect();
            let elipsis = if linea.len() < texto.len() { "…" } else { "" };
            let cantidad = lineas.len();
            let unidad = if cantidad == 1 { "línea" } else { "líneas" };
            format!("{cantidad} {unidad} en el primer trozo: {linea}{elipsis}")
        }
        Some(Region::Rico { .. }) => "La primera región es un bloque rico.".into(),
        None => return "El documento no tiene regiones.".into(),
    };
    let total = mapa.regiones.len();
    if total > 1 {
        format!("Región 1 de {total} · {detalle}")
    } else {
        detalle
    }
}

#[cfg(test)]
mod tests {
    use super::muestra;
    use sutrela_app::tramos::MAX_LINEAS_POR_TROZO;

    #[test]
    fn distingue_un_bloque_rico_inicial_del_texto_que_le_sigue() {
        let lectura = muestra("```txt\nprivado del bloque\n```\n\nÚltimo párrafo\n");
        assert_eq!(
            lectura,
            "Región 1 de 2 · La primera región es un bloque rico."
        );
        assert_eq!(muestra(""), "El documento no tiene regiones.");
    }

    #[test]
    fn cuenta_como_regiones_distintas_los_trozos_de_un_mismo_tramo() {
        let tope = MAX_LINEAS_POR_TROZO;
        let texto = vec!["Línea"; tope + 1].join("\n\n");
        assert_eq!(
            muestra(&texto),
            format!("Región 1 de 2 · {tope} líneas en el primer trozo: Línea…")
        );
    }

    #[test]
    fn la_elipsis_solo_aparece_si_hay_texto_omitido_y_no_corta_bytes_utf8() {
        let linea = "á".repeat(120);
        assert_eq!(
            muestra(&linea),
            format!("1 línea en el primer trozo: {linea}")
        );
        assert_eq!(
            muestra(&format!("{linea}ñ")),
            format!("1 línea en el primer trozo: {linea}…")
        );
    }
}
