//! Fontes Liberation embutidas, com as mesmas larguras de Arial e Times New Roman.

use std::sync::LazyLock;

use fulgur::AssetBundle;

struct Familia {
    /// A família e os nomes usados nos templates que caem nela.
    nomes: &'static [&'static str],
    faces: [Face; 4],
}

struct Face {
    /// Nome que aparece na lista de fontes do PDF.
    postscript: &'static str,
    bytes: &'static [u8],
}

macro_rules! face {
    ($postscript:literal, $arquivo:literal) => {
        Face {
            postscript: $postscript,
            bytes: include_bytes!(concat!("../fontes/", $arquivo)),
        }
    };
}

/// A primeira é a padrão: o fulgur a usa em todas as famílias genéricas.
static FAMILIAS: [Familia; 2] = [
    Familia {
        nomes: &["Liberation Sans", "Arial", "Helvetica"],
        faces: [
            face!("LiberationSans", "LiberationSans-Regular.ttf"),
            face!("LiberationSans-Bold", "LiberationSans-Bold.ttf"),
            face!("LiberationSans-Italic", "LiberationSans-Italic.ttf"),
            face!("LiberationSans-BoldItalic", "LiberationSans-BoldItalic.ttf"),
        ],
    },
    Familia {
        nomes: &["Liberation Serif", "Times New Roman", "Times", "Georgia"],
        faces: [
            face!("LiberationSerif", "LiberationSerif-Regular.ttf"),
            face!("LiberationSerif-Bold", "LiberationSerif-Bold.ttf"),
            face!("LiberationSerif-Italic", "LiberationSerif-Italic.ttf"),
            face!(
                "LiberationSerif-BoldItalic",
                "LiberationSerif-BoldItalic.ttf"
            ),
        ],
    },
];

/// Cada fonte registrada uma vez por nome.
///
/// O fulgur só registra a fonte pelo nome gravado nela, daí as cópias renomeadas. `@font-face` não
/// serve de apelido: o Raikiri guarda uma regra por família e perderia o negrito e o itálico.
pub(crate) fn embutidas() -> AssetBundle {
    static PACOTE: LazyLock<AssetBundle> = LazyLock::new(|| {
        let mut pacote = AssetBundle::new();
        for familia in &FAMILIAS {
            for nome in familia.nomes {
                for face in &familia.faces {
                    pacote
                        .add_font_bytes(renomear(face, nome))
                        .expect("fonte embutida válida");
                }
            }
        }
        pacote
    });
    // Barato: as fontes ficam em `Arc`.
    PACOTE.clone()
}

/// Copia a fonte trocando o nome da família: põe uma tabela `name` nova no fim do arquivo e aponta
/// o diretório de tabelas para ela. A soma de verificação fica desatualizada; o motor não a confere.
fn renomear(face: &Face, familia: &str) -> Vec<u8> {
    let mut fonte = face.bytes.to_vec();
    fonte.resize(fonte.len().next_multiple_of(4), 0);
    let tabela = tabela_name(familia, face.postscript);
    let inicio = fonte.len() as u32;

    let total = usize::from(u16::from_be_bytes([fonte[4], fonte[5]]));
    let entrada = (0..total)
        .map(|i| 12 + 16 * i)
        .find(|&p| &fonte[p..p + 4] == b"name")
        .expect("fonte embutida com tabela name");
    fonte[entrada + 8..entrada + 12].copy_from_slice(&inicio.to_be_bytes());
    fonte[entrada + 12..entrada + 16].copy_from_slice(&(tabela.len() as u32).to_be_bytes());

    fonte.extend(tabela);
    fonte
}

/// Tabela `name` versão 0 só com a família (id 1) e o nome PostScript (id 6).
fn tabela_name(familia: &str, postscript: &str) -> Vec<u8> {
    const WINDOWS_UNICODE_INGLES: [u16; 3] = [3, 1, 0x0409];
    let nomes = [(1u16, familia), (6, postscript)];

    let mut campos = vec![0, nomes.len() as u16, 6 + 12 * nomes.len() as u16];
    let mut textos: Vec<u16> = Vec::new();
    for (id, nome) in nomes {
        let posicao = 2 * textos.len() as u16;
        textos.extend(nome.encode_utf16());
        let tamanho = 2 * textos.len() as u16 - posicao;
        campos.extend(WINDOWS_UNICODE_INGLES);
        campos.extend([id, tamanho, posicao]);
    }
    campos.extend(textos);
    campos.into_iter().flat_map(u16::to_be_bytes).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::gerar_pdf;

    /// Nome PostScript da fonte de um parágrafo com o `estilo` dado.
    fn fonte(estilo: &str) -> String {
        let html = format!("<html><body><p style='{estilo}'>Dragão Capivara</p></body></html>");
        let pdf = gerar_pdf(&html, Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
        let texto = String::from_utf8_lossy(&pdf);
        let (_, resto) = texto.split_once("/BaseFont /").expect("PDF com fonte");
        let nome = resto.split_whitespace().next().unwrap();
        // O subconjunto embutido leva um prefixo: `ABCDEF+LiberationSans`.
        nome.split_once('+').map_or(nome, |(_, n)| n).to_string()
    }

    #[test]
    fn nomes_de_template_usam_a_fonte_embutida() {
        let casos = [
            ("Arial", "LiberationSans"),
            ("Helvetica", "LiberationSans"),
            ("Inexistente, sans-serif", "LiberationSans"),
            ("\"Times New Roman\"", "LiberationSerif"),
            ("Times", "LiberationSerif"),
            ("Georgia, serif", "LiberationSerif"),
        ];
        let variantes = [
            ("", ""),
            ("font-weight: bold;", "-Bold"),
            ("font-style: italic;", "-Italic"),
            ("font-weight: bold; font-style: italic;", "-BoldItalic"),
        ];
        for (familia, esperada) in casos {
            for (estilo, sufixo) in variantes {
                assert_eq!(
                    fonte(&format!("{estilo} font-family: {familia}")),
                    format!("{esperada}{sufixo}"),
                    "{estilo} {familia}"
                );
            }
        }
    }
}
