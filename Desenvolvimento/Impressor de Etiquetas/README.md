# Consult Etiquetas

Programa próprio (Windows, .exe) para imprimir etiquetas em folha A4/Carta.
Não usa código, imagens nem marca de terceiros. Não precisa instalar nada: roda com o .NET Framework que já vem no Windows 10/11.

## Como usar
1. Abra `ConsultEtiquetas.exe`. Se o Windows mostrar "O Windows protegeu o computador", clique em **Mais informações > Executar assim mesmo** (o programa não tem assinatura digital).
2. **Folha de etiquetas**: já vem no CA4363 (38,1 x 99,0 mm, 14 por folha). Tem outros formatos e o "Personalizado".
3. **O que imprimir**, de três jeitos:
   - **Colar endereços...**: cole o texto (do Google Maps, de uma lista, do Excel ou o .md da pesquisa). O programa separa Empresa, Rua, Número, Complemento, Bairro, Cidade, UF, CEP e Telefone e mostra numa tabela para conferir. O que ficou faltando aparece em amarelo e dá para corrigir na própria tabela. Também dá para adicionar à lista que já está aberta.
   - **Importar arquivo...**: Excel (.xlsx), CSV ou texto/.md (ex.: `Cascavel - Enderecos por categoria.md`, que já entra com a coluna Categoria).
   - **Texto fixo**: a mesma etiqueta repetida.
   Embaixo da prévia tem **Categoria** e **Buscar** para filtrar. Só imprime o que está marcado e aparece no filtro. A lista colada fica salva para a próxima vez.
4. **Texto da etiqueta**: escreva o texto e use `{NomeDaColuna}` para puxar da planilha. Se todos os campos de uma linha estiverem vazios, a linha some. A fonte diminui sozinha quando o texto não cabe.
5. **Impressão**:
   - "Começar na etiq." pula etiquetas já usadas (ou clique na etiqueta na prévia).
   - Primeira vez: clique **Imprimir página de teste (grade)** em papel comum, coloque por cima da folha de etiquetas contra a luz e veja o desvio. Corrija em **Ajuste horiz./vert.** (mm). O ajuste fica salvo.
   - Na janela de impressão, use escala 100% / "Tamanho real" e papel A4.

## Arquivos
- `ConsultEtiquetas.exe`: o programa
- `codigo/*.cs`: código-fonte (C#): `ImpressorEtiquetas.cs` (janela e impressão), `AddressParser.cs` (separa endereços), `PasteForm.cs` (janela Colar endereços)
- `codigo/build.bat`: recompila o .exe no próprio Windows
- Configurações salvas em `%APPDATA%\ConsultEtiquetas\config.txt`

## Medidas do CA4363 usadas
Margem superior 15,15 mm, margem esquerda 4,7 mm, etiqueta 99,0 x 38,1 mm, espaço entre colunas 2,6 mm, 2 colunas x 7 linhas.
São as medidas padrão do formato A4363. Confirme com a página de teste.

## Próximos passos possíveis
Código de barras e QR Code, imagem/logo na etiqueta, salvar vários layouts.
