# Limitações do fulgur

Valem para a versão 0.46.0, usada pelo papiro com o motor Raikiri, que é experimental.

## Tabelas

| Problema | O que fazer |
|---|---|
| Com `border-collapse: collapse`, a borda superior do `<thead>` repetido no topo da página seguinte sai com metade da largura; se a borda for grossa, o cabeçalho ainda cobre parte da primeira linha ([#1171](https://github.com/fulgur-rs/fulgur/issues/1171)). | Usar borda fina: com 1px quase não se nota. |
| O fundo de um `<tr>` cobre a célula com `rowspan` vinda de linha anterior ([#986](https://github.com/fulgur-rs/fulgur/issues/986)). | Pôr o fundo nas células, não na linha. |

## Fontes

| Problema | O que fazer |
|---|---|
| Toda família genérica usa a mesma fonte: `serif` e `monospace` sozinhos saem em Liberation Sans. | Escrever `"Times New Roman", serif`. Para largura fixa, usar `@font-face`. |
| De várias regras `@font-face` com a mesma `font-family`, só a última vale; negrito e itálico se perdem ([#1172](https://github.com/fulgur-rs/fulgur/issues/1172)). | Dar um nome a cada variante (`Grifo`, `Grifo Negrito`). |

## Cabeçalho e rodapé de página

| Problema | O que fazer |
|---|---|
| Um elemento `position: running()` herda o alinhamento de onde está no documento, não o da caixa de margem. | Declarar `text-align` no próprio elemento. |

## Outras

- Imagem de CSS (`background-image`) que não é encontrada é ignorada, sem erro.
- O texto copiado ou extraído do PDF pode sair fora de ordem: uma caixa `inline-block` vem antes da
  linha que a precede. O visual não é afetado.
- Não encontramos opção para gerar PDF/A, só PDF/UA, que o papiro ainda não expõe.
- Sem CSS que diga o contrário, a página tem margem de 2 cm e a letra é sem serifa. O openhtmltopdf e
  o Flying Saucer usam 0,5 polegada e Times. Para um template vindo deles sair parecido:

  ```css
  @page { size: A4; margin: 0.5in; }
  body { font-family: "Times New Roman", serif; }
  ```
