//! Template HTML com `${placeholders}` + JSON → PDF.
//!
//! [`preencher`] produz o HTML e [`gerar_pdf`] o converte.

mod ajustes;
mod template;

use std::path::Path;

use fulgur::{Engine, asset::AssetBundle};

pub use template::{Erro, Motivo, preencher};

const IMAGENS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

/// Converte HTML em PDF.
///
/// CSS externo e imagens vêm só de `pasta_base`. Imagens precisam estar direto nela, não em
/// subpastas, e são referenciadas pelo nome do arquivo.
///
/// Limite do fulgur 0.45: SVG em `<img>` é ignorado; embutir o `<svg>` no HTML.
pub fn gerar_pdf(html: &str, pasta_base: &Path) -> fulgur::Result<Vec<u8>> {
    Engine::builder()
        .base_path(pasta_base)
        .assets(imagens(pasta_base)?)
        .build()
        .render(&ajustes::esconder_running(html))
}

/// O fulgur não busca `<img src>` no disco: cada imagem precisa ser registrada antes.
fn imagens(pasta: &Path) -> fulgur::Result<AssetBundle> {
    let mut assets = AssetBundle::new();
    for entrada in std::fs::read_dir(pasta)? {
        let caminho = entrada?.path();
        let eh_imagem = caminho
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| IMAGENS.iter().any(|i| e.eq_ignore_ascii_case(i)));
        if let (true, Some(nome)) = (eh_imagem, caminho.file_name().and_then(|n| n.to_str())) {
            assets.add_image_file(nome, &caminho)?;
        }
    }
    Ok(assets)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sem `element()` que o use, um elemento `running()` não aparece em lugar nenhum.
    #[test]
    fn running_em_style_nao_sai_no_corpo() {
        let pdf = |css: &str| {
            let html = format!(
                "<html><head><style>.topo {{ {css} }}</style></head>\
                 <body><div class=\"topo\">Topo</div><p>Corpo</p></body></html>"
            );
            gerar_pdf(&html, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let escondido = pdf("display: none");

        assert_eq!(pdf("position: running(topo)"), escondido);
        assert_ne!(pdf("color: black"), escondido);
    }
}
