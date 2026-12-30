//! Template HTML com `${placeholders}` + JSON → PDF.
//!
//! [`preencher`] produz o HTML e [`gerar_pdf`] o converte.

mod fontes;
mod imagens;
mod template;

use std::{fmt, path::Path};

use fulgur::{Backend, Engine, EngineExt};

pub use imagens::{ErroImagem, MotivoImagem};
pub use template::{Erro, Motivo, preencher};

/// Erro ao gerar o PDF.
#[derive(Debug)]
#[non_exhaustive]
pub enum ErroPdf {
    Imagem(ErroImagem),
    Motor(ErroMotor),
}

/// Falha do motor de PDF ou no acesso à pasta base. O tipo do motor fica escondido para que uma
/// atualização dele não quebre quem usa esta crate.
#[derive(Debug)]
pub struct ErroMotor(fulgur::Error);

impl fmt::Display for ErroMotor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for ErroMotor {}

impl fmt::Display for ErroPdf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Imagem(e) => e.fmt(f),
            Self::Motor(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ErroPdf {}

impl From<ErroImagem> for ErroPdf {
    fn from(e: ErroImagem) -> Self {
        Self::Imagem(e)
    }
}

/// Função, e não `From`, que faria parte da API pública.
fn erro_motor(e: impl Into<fulgur::Error>) -> ErroPdf {
    ErroPdf::Motor(ErroMotor(e.into()))
}

/// Converte HTML em PDF.
///
/// CSS externo e imagens são lidos de `pasta_base` e suas subpastas; nada fora dela é lido, nem
/// da rede. Um `<img>` que não pode ser carregado é erro; imagem de CSS que falta é ignorada.
///
/// As fontes do sistema não são usadas, para o PDF sair igual em qualquer máquina. Liberation Sans e
/// Serif vêm embutidas: `Arial` e `Helvetica` usam a primeira; `Times New Roman`, `Times` e
/// `Georgia`, a segunda. Outra família precisa de `@font-face` com arquivo na `pasta_base`; sem
/// isso, sai em Liberation Sans. O mesmo vale para `serif` sozinho, pois o fulgur não deixa escolher
/// a fonte de cada família genérica: escreva `"Times New Roman", serif`.
///
/// Um elemento `position: running()` herda o alinhamento de onde está no documento, não o da caixa
/// de margem: para centralizar o cabeçalho, declare `text-align: center` nele.
///
/// Os defeitos conhecidos do motor, e como contorná-los no CSS do template, estão em
/// [LIMITACOES.md](https://github.com/pablorobert/papiro-rs/blob/main/LIMITACOES.md).
pub fn gerar_pdf(html: &str, pasta_base: &Path) -> Result<Vec<u8>, ErroPdf> {
    imagens::conferir(html, pasta_base)?;
    Engine::builder()
        .base_path(pasta_base)
        .assets(fontes::embutidas())
        .system_fonts(false)
        .build()
        .render_html_with(Backend::Raikiri, html)
        .map_err(erro_motor)
}

/// Fixam o que o motor Blitz errava, para uma atualização do fulgur não trazer de volta.
#[cfg(test)]
mod tests {
    use super::*;

    fn pdf(css: &str, corpo: &str) -> Vec<u8> {
        let html = format!("<html><head><style>{css}</style></head><body>{corpo}</body></html>");
        gerar_pdf(&html, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// Sem `element()` que o use, um elemento `running()` não aparece em lugar nenhum.
    #[test]
    fn running_em_style_nao_sai_no_corpo() {
        let corpo = "<div class=\"topo\">Topo</div><p>Corpo</p>";
        let escondido = pdf(".topo { display: none }", corpo);

        assert_eq!(pdf(".topo { position: running(topo) }", corpo), escondido);
        assert_ne!(pdf("", corpo), escondido);
    }

    #[test]
    fn css_de_tabela_e_recuo_tem_efeito() {
        let tabela = "<table><tr><td>a</td><td>b</td></tr></table>";
        let borda = "td { border: 1px solid black }";
        assert_ne!(
            pdf(
                &format!("{borda} table {{ border-collapse: collapse }}"),
                tabela
            ),
            pdf(borda, tabela)
        );
        assert_ne!(
            pdf(
                "table { border-collapse: collapse } tr { border: 1px solid red }",
                tabela
            ),
            pdf("table { border-collapse: collapse }", tabela)
        );
        assert_ne!(
            pdf(
                "",
                "<table><tr><td rowspan=\"2\">a</td><td>b</td></tr><tr><td>c</td></tr></table>"
            ),
            pdf(
                "",
                "<table><tr><td>a</td><td>b</td></tr><tr><td>c</td></tr></table>"
            )
        );
        assert_ne!(
            pdf("p { text-indent: 3em }", "<p>Dragão</p>"),
            pdf("", "<p>Dragão</p>")
        );
    }

    #[test]
    fn nao_le_css_fora_da_pasta_base() {
        let raiz = std::env::temp_dir().join(format!("papiro-{}", std::process::id()));
        let base = raiz.join("base");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(raiz.join("fora.css"), "p { color: red }").unwrap();
        std::fs::write(base.join("dentro.css"), "p { color: red }").unwrap();
        let com_css = |href: &str| {
            let html = format!(
                "<html><head><link rel=\"stylesheet\" href=\"{href}\"></head>\
                 <body><p>Dragão</p></body></html>"
            );
            gerar_pdf(&html, &base).unwrap()
        };

        let sem_efeito = com_css("inexistente.css");
        let dentro = com_css("dentro.css");
        let fora = com_css("../fora.css");
        std::fs::remove_dir_all(&raiz).unwrap();

        assert_ne!(dentro, sem_efeito);
        assert_eq!(fora, sem_efeito);
    }
}
