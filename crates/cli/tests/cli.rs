use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

const TEMPLATE: &str = "../../exemplos/dragao/template.html";
const DADOS: &str = "../../exemplos/dragao/dados.json";

/// Roda o papiro com a saída padrão capturada, ou seja, fora de um terminal.
fn papiro(args: &[&str], entrada: &str) -> Output {
    let mut processo = Command::new(env!("CARGO_BIN_EXE_papiro"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    processo
        .stdin
        .take()
        .unwrap()
        .write_all(entrada.as_bytes())
        .unwrap();
    processo.wait_with_output().unwrap()
}

#[test]
fn le_da_entrada_padrao_e_grava_na_saida_padrao() {
    let dados = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(DADOS)).unwrap();
    let saida = papiro(&[TEMPLATE, "-"], &dados);

    assert!(saida.status.success());
    assert!(saida.stdout.starts_with(b"%PDF-"));
    assert!(saida.stderr.is_empty());
}

#[test]
fn html_grava_o_template_preenchido() {
    let saida = papiro(&[TEMPLATE, DADOS, "--html"], "");
    let html = String::from_utf8(saida.stdout).unwrap();

    assert!(html.contains("<strong>Fumaça</strong>"));
}

#[test]
fn output_grava_no_arquivo_e_nada_na_saida_padrao() {
    let arquivo = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dragao.pdf");
    let saida = papiro(&[TEMPLATE, DADOS, "-o", arquivo.to_str().unwrap()], "");

    assert!(saida.status.success());
    assert!(saida.stdout.is_empty());
    assert!(fs::read(&arquivo).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn json_invalido_falha_sem_mostrar_os_dados() {
    let saida = papiro(&[TEMPLATE, "-"], "{\"tutor\": segredo}");
    let erro = String::from_utf8(saida.stderr).unwrap();

    assert_eq!(saida.status.code(), Some(1));
    assert!(saida.stdout.is_empty());
    assert!(erro.starts_with("erro: entrada padrão: "));
    assert!(!erro.contains("segredo"));
}
