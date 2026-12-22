use std::{env, error::Error, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let [template, dados, saida] = args.as_slice() else {
        eprintln!("uso: rustpdf <template.html> <dados.json> <saida.pdf|saida.html>");
        return ExitCode::from(2);
    };

    match executar(template, dados, saida) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::FAILURE
        }
    }
}

fn executar(template: &str, dados: &str, saida: &str) -> Result<(), Box<dyn Error>> {
    let fonte = ler(template)?;
    let json = serde_json::from_str(&ler(dados)?).map_err(|e| format!("{dados}: {e}"))?;
    let html = rustpdf_core::preencher(&fonte, &json).map_err(|e| format!("{template}: {e}"))?;

    // Saída .html serve para depurar o preenchimento sem passar pelo motor.
    let bytes = if Path::new(saida).extension().is_some_and(|e| e == "html") {
        html.into_bytes()
    } else {
        let pasta = fs::canonicalize(template)?;
        rustpdf_core::gerar_pdf(&html, pasta.parent().unwrap_or(Path::new(".")))?
    };

    fs::write(saida, bytes).map_err(|e| format!("{saida}: {e}"))?;
    Ok(())
}

fn ler(caminho: &str) -> Result<String, String> {
    fs::read_to_string(caminho).map_err(|e| format!("{caminho}: {e}"))
}
