# Mover XML

Recorta (move) todos os `.xml` de uma pasta, em qualquer subpasta, e joga
**tudo solto** numa pasta de destino. Serve para juntar os XML de uma empresa
ou grupo num lugar só, para organizar depois.

## Como usar

1. Dê dois cliques em **`Abrir Mover XML.bat`** (ou rode `Move-Xml-GUI.ps1`).
2. **Origem:** a pasta da empresa ou do grupo (ex.: `PERFETTO - GRUPO`).
3. **Destino:** onde os XML vão ficar (ex.: outro disco).
4. **Pasta no destino:** já vem com o nome da origem; pode trocar.
5. Clique **Rodar** com "Executar de verdade" **desmarcado**: é só uma
   simulação, mostra na tela o que seria movido.
6. Conferiu? Marque **Executar de verdade (MOVER)** e clique **Rodar** de novo.

Resultado:

```
ORIGEM:  PERFETTO - GRUPO\PDC COMERCIO\TRABALHOS\...\a.xml
         PERFETTO - GRUPO\PERFETTO ALIMENTOS\ARQUIVOS DIGITAIS\...\b.xml
DESTINO: <destino>\PERFETTO - GRUPO\a.xml
         <destino>\PERFETTO - GRUPO\b.xml
```

### Opção "Uma pasta por subpasta da origem"

Para quando a origem tem **vários grupos/empresas** (ex.: `TESTE DOS XML DE PASTAS`).
Cada pasta de 1º nível da origem vira uma pasta no destino, com tudo solto dentro:
`<destino>\PERFETTO - GRUPO\*.xml`, `<destino>\ORDETECH\*.xml`...

## Bom saber

- **Isto MOVE**: os arquivos saem da origem. Por isso sempre simule antes.
- **Nome repetido é sobrescrito** (fica o último).
- **Limite teste:** move só os N primeiros XML, para testar. 0 = todos.
- Duplo clique numa linha da tabela abre a pasta de origem do arquivo.
- Tudo fica registrado em `logs\` (CSV com origem → destino de cada XML).
- Pastas sem permissão não travam: vão para `logs\problemas_*.txt`.
