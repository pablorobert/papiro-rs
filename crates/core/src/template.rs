use std::fmt;

use serde_json::Value;

/// Erro de preenchimento. Nunca carrega valores do JSON, que podem ser dados pessoais.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erro {
    pub linha: usize,
    pub motivo: Motivo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Motivo {
    CampoAusente(String),
    /// O campo é lista ou objeto, que não têm representação em texto.
    CampoNaoTextual(String),
    FiltroDesconhecido(String),
    PlaceholderVazio,
    PlaceholderNaoFechado,
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "linha {}: ", self.linha)?;
        match &self.motivo {
            Motivo::CampoAusente(c) => write!(f, "campo `{c}` não existe no JSON"),
            Motivo::CampoNaoTextual(c) => write!(f, "campo `{c}` é lista ou objeto"),
            Motivo::FiltroDesconhecido(n) => write!(f, "filtro `{n}` desconhecido (use `html`)"),
            Motivo::PlaceholderVazio => write!(f, "placeholder sem nome de campo"),
            Motivo::PlaceholderNaoFechado => write!(f, "placeholder sem `}}` na mesma linha"),
        }
    }
}

impl std::error::Error for Erro {}

/// Substitui os placeholders do template pelos valores do JSON.
///
/// - `${campo}`: texto, com HTML escapado
/// - `${campo | html}`: HTML cru; quem chama responde pela limpeza
/// - `${dragao.nome}`: campo aninhado
/// - `$${campo}`: sai literalmente `${campo}`
///
/// `null` vira vazio. Valores substituídos não são reprocessados.
pub fn preencher(template: &str, dados: &Value) -> Result<String, Erro> {
    let mut saida = String::with_capacity(template.len());
    let mut pos = 0;

    while let Some(achado) = template[pos..].find("${") {
        let inicio = pos + achado;
        let antes = &template[pos..inicio];

        if let Some(literal) = antes.strip_suffix('$') {
            saida.push_str(literal);
            saida.push_str("${");
            pos = inicio + 2;
            continue;
        }
        saida.push_str(antes);

        let erro = |motivo| Erro {
            linha: template[..inicio].matches('\n').count() + 1,
            motivo,
        };

        let resto = &template[inicio + 2..];
        let fim = resto
            .find(['}', '\n'])
            .filter(|&i| resto.as_bytes()[i] == b'}')
            .ok_or_else(|| erro(Motivo::PlaceholderNaoFechado))?;

        substituir(&resto[..fim], dados, &mut saida).map_err(erro)?;
        pos = inicio + 2 + fim + 1;
    }

    saida.push_str(&template[pos..]);
    Ok(saida)
}

fn substituir(expressao: &str, dados: &Value, saida: &mut String) -> Result<(), Motivo> {
    let (campo, filtro) = match expressao.split_once('|') {
        Some((campo, filtro)) => (campo.trim(), Some(filtro.trim())),
        None => (expressao.trim(), None),
    };
    if campo.is_empty() {
        return Err(Motivo::PlaceholderVazio);
    }
    let cru = match filtro {
        None => false,
        Some("html") => true,
        Some(outro) => return Err(Motivo::FiltroDesconhecido(outro.to_owned())),
    };

    let valor = campo
        .split('.')
        .try_fold(dados, |atual, chave| atual.get(chave))
        .ok_or_else(|| Motivo::CampoAusente(campo.to_owned()))?;

    let texto = match valor {
        Value::Null => return Ok(()),
        Value::String(s) => s.clone(),
        Value::Bool(_) | Value::Number(_) => valor.to_string(),
        Value::Array(_) | Value::Object(_) => {
            return Err(Motivo::CampoNaoTextual(campo.to_owned()));
        }
    };

    if cru {
        saida.push_str(&texto);
    } else {
        escapar(&texto, saida);
    }
    Ok(())
}

fn escapar(texto: &str, saida: &mut String) {
    for c in texto.chars() {
        match c {
            '&' => saida.push_str("&amp;"),
            '<' => saida.push_str("&lt;"),
            '>' => saida.push_str("&gt;"),
            '"' => saida.push_str("&quot;"),
            '\'' => saida.push_str("&#39;"),
            _ => saida.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn ok(template: &str, dados: Value) -> String {
        preencher(template, &dados).unwrap()
    }

    fn falha(template: &str, dados: Value) -> (usize, Motivo) {
        let e = preencher(template, &dados).unwrap_err();
        (e.linha, e.motivo)
    }

    #[test]
    fn escapa_por_padrao_e_filtro_html_mantem_cru() {
        let dados = json!({"v": "<b>\"A\" & 'B'</b>"});
        assert_eq!(
            ok("${v}", dados.clone()),
            "&lt;b&gt;&quot;A&quot; &amp; &#39;B&#39;&lt;/b&gt;"
        );
        assert_eq!(
            ok("${v | html}${v|html}", dados),
            "<b>\"A\" & 'B'</b>".repeat(2)
        );
    }

    #[test]
    fn aceita_hifen_acento_e_campo_aninhado() {
        let dados = json!({"cor-escama": "âmbar", "dragao": {"nome": "Fumaça"}});
        assert_eq!(
            ok("dragão ${cor-escama}: ${dragao.nome}!", dados),
            "dragão âmbar: Fumaça!"
        );
    }

    #[test]
    fn converte_escalares_e_null_vira_vazio() {
        assert_eq!(
            ok("[${n}][${b}][${x}]", json!({"n": 12, "b": true, "x": null})),
            "[12][true][]"
        );
    }

    #[test]
    fn valor_nao_e_reprocessado() {
        assert_eq!(ok("${a | html}", json!({"a": "${b}", "b": "x"})), "${b}");
    }

    #[test]
    fn cifrao_duplo_sai_literal() {
        assert_eq!(ok("R$ 10 $${a} ${a}", json!({"a": 1})), "R$ 10 ${a} 1");
    }

    #[test]
    fn erros_indicam_linha_e_campo() {
        assert_eq!(
            falha("a\nb ${nome}", json!({})),
            (2, Motivo::CampoAusente("nome".into()))
        );
        assert_eq!(
            falha("${a.b}", json!({"a": "texto"})),
            (1, Motivo::CampoAusente("a.b".into()))
        );
        assert_eq!(
            falha("${l}", json!({"l": []})),
            (1, Motivo::CampoNaoTextual("l".into()))
        );
        assert_eq!(
            falha("${a | raw}", json!({"a": 1})),
            (1, Motivo::FiltroDesconhecido("raw".into()))
        );
        assert_eq!(falha("${ }", json!({})), (1, Motivo::PlaceholderVazio));
        assert_eq!(
            falha("${a\n}", json!({"a": 1})),
            (1, Motivo::PlaceholderNaoFechado)
        );
    }
}
