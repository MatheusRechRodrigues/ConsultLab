#!/bin/sh
# Compila a referencia C# (Harness.cs + o codigo ORIGINAL de ../../codigo, sem alterar nada la).
cd "$(dirname "$0")" && mkdir -p bin && \
/c/Windows/Microsoft.NET/Framework64/v4.0.30319/csc.exe -nologo -target:exe -platform:x64 \
  -main:ConsultEtiquetas.Ref.Program -out:bin\\harness.exe \
  -r:System.Windows.Forms.dll -r:System.Drawing.dll -r:System.Data.dll -r:System.Data.DataSetExtensions.dll \
  -r:System.Core.dll -r:System.Xml.dll -r:System.IO.Compression.dll -r:System.IO.Compression.FileSystem.dll \
  -r:System.Web.Extensions.dll \
  Harness.cs '..\..\codigo\AddressParser.cs' '..\..\codigo\ImpressorEtiquetas.cs' '..\..\codigo\PasteForm.cs'
