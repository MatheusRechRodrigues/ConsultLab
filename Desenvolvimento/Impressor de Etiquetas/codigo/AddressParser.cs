// Separa enderecos colados (Google Maps, listas, planilhas) em campos.
using System;
using System.Collections.Generic;
using System.Data;
using System.Linq;
using System.Text.RegularExpressions;

namespace ConsultEtiquetas
{
    public class AddressRecord
    {
        public string Categoria = "", Empresa = "", Rua = "", Numero = "", Complemento = "",
                      Bairro = "", Cidade = "", UF = "", CEP = "", Telefone = "", Original = "";
    }

    public static class AddressParser
    {
        public static readonly string[] Columns = { "Categoria", "Empresa", "Rua", "Número", "Complemento", "Bairro", "Cidade", "UF", "CEP", "Telefone", "Endereço original" };

        static readonly Regex CepRx = new Regex(@"\b(\d{5})-?(\d{3})\b");
        static readonly Regex UfRx = new Regex(@"^(.*?)\s*[-–/]\s*([A-Z]{2})$");
        static readonly Regex StreetStartRx = new Regex(@"^(R\.|Rua|Av\.?|Avenida|Rod\.?|Rodovia|Al\.|Alameda|Tv\.|Travessa|Estr\.|Estrada|Pç\.|Pça\.?|Praça|Largo|Lgo\.|BR[- ]\d|PR[- ]\d|SC[- ]\d|SP[- ]\d|Linha|Via|Viela|Servidão|Quadra|Q\.)(?=[\s\d,]|$)", RegexOptions.IgnoreCase);
        static readonly Regex UfEndRx = new Regex(@"\s[-–]\s[A-Z]{2}(,|$|\s)");
        static readonly Regex PhoneRx = new Regex(@"\(?\d{2}\)?\s?\d{4,5}-?\d{4}");

        static string Clean(string s)
        {
            s = s.Replace(" ", " ").Trim();
            s = Regex.Replace(s, @"^#+\s*", "");
            s = Regex.Replace(s, @"^(\d+[\.\)]|[-*•])\s+", "");      // numeracao / marcador
            s = Regex.Replace(s, @"\*\([^)]*\)\*", "");              // *(observacao)*
            s = s.Replace("**", "").Replace("__", "");
            s = Regex.Replace(s, @"\s*\((CEP|sem|n[aã]o)[^)]*\)", "", RegexOptions.IgnoreCase);
            return Regex.Replace(s, @"\s+", " ").Trim().Trim('*').Trim();
        }

        public static bool LooksLikeAddress(string s)
        {
            if (string.IsNullOrWhiteSpace(s)) return false;
            if (CepRx.IsMatch(s) && !PhoneRx.IsMatch(s.Replace(CepRx.Match(s).Value, ""))) return true;
            if (CepRx.IsMatch(s)) return true;
            if (StreetStartRx.IsMatch(s) && (s.Contains(",") || s.Contains(" - "))) return true;
            if (UfEndRx.IsMatch(s) && (s.Contains(",") || StreetStartRx.IsMatch(s))) return true;
            return false;
        }

        static bool IsNoise(string raw, string s)
        {
            if (s.Length == 0) return true;
            if (Regex.IsMatch(s, @"^(Nota|Tel\.?|Telefone|Fonte|Critério|Aberto|Fechado|Fecha|Abre|Horário|Site|Rotas|Ligar|Salvar|Compartilhar)\b", RegexOptions.IgnoreCase)) return true;
            if (Regex.IsMatch(s, @"avalia[çc][õo]es?|avalia[çc][ãa]o", RegexOptions.IgnoreCase)) return true;
            if (Regex.IsMatch(s, @"^\d[,.]\d(\s*\(\d+\))?$")) return true;   // 4,8 (120)
            if (Regex.IsMatch(s, @"^[\d\s()+-]+$")) return true;              // so telefone/numero
            return false;
        }

        // Le o texto colado. Cada bloco = nome (opcional) + endereco. Titulos (#) viram Categoria.
        public static List<AddressRecord> Parse(string text, out int ignored)
        {
            int ign = 0;
            var list = new List<AddressRecord>();
            string category = "";
            AddressRecord cur = null;
            var pendingNames = new List<string>();

            Action close = () =>
            {
                if (cur != null) list.Add(cur);
                else if (pendingNames.Count > 0) ign++;
                cur = null; pendingNames.Clear();
            };

            foreach (var rawLine in text.Replace("\r", "").Split('\n'))
            {
                string raw = rawLine.Trim();
                if (raw.Length == 0) { close(); continue; }
                if (raw.StartsWith("#"))
                {
                    close();
                    category = Regex.Replace(Clean(raw), @"\s*\(\d+\)\s*$", "");
                    continue;
                }

                // telefone em linhas de detalhe
                string s = Clean(raw);
                var tel = Regex.Match(raw, @"Tel(efone)?\.?:?\s*(" + PhoneRx + ")", RegexOptions.IgnoreCase);
                if (tel.Success && cur != null && cur.Telefone == "") cur.Telefone = tel.Groups[2].Value;

                // linha de planilha com TAB: nome + endereco na mesma linha
                if (raw.Contains("\t"))
                {
                    close();
                    var parts = raw.Split('\t').Select(Clean).Where(p => p.Length > 0).ToList();
                    var addrParts = parts.Where(LooksLikeAddress).ToList();
                    if (addrParts.Count == 0) { ign++; continue; }
                    var r = FromAddress(string.Join(", ", addrParts));
                    r.Empresa = parts.FirstOrDefault(p => !LooksLikeAddress(p) && !IsNoise(p, p)) ?? "";
                    r.Categoria = category;
                    r.Telefone = parts.FirstOrDefault(p => Regex.IsMatch(p, @"^\+?[\d\s()-]{8,}$")) ?? "";
                    list.Add(r);
                    continue;
                }

                // "Categoria · R. X, 123" (copiado da lista do Maps)
                string addrCandidate = s;
                if (s.Contains("·"))
                {
                    var piece = s.Split('·').Select(p => p.Trim()).FirstOrDefault(LooksLikeAddress);
                    if (piece != null) addrCandidate = piece;
                }

                if (LooksLikeAddress(addrCandidate) && !s.StartsWith("Nota", StringComparison.OrdinalIgnoreCase))
                {
                    if (cur != null) close();
                    cur = FromAddress(addrCandidate);
                    cur.Categoria = category;
                    // "Empresa, R. X, 123..." na mesma linha
                    if (pendingNames.Count == 0)
                    {
                        var m = Regex.Match(addrCandidate, @"^([^,]+?)\s*[,–-]\s*(" + StreetStartRx.ToString().TrimStart('^') + ".*)$", RegexOptions.IgnoreCase);
                        if (m.Success && !StreetStartRx.IsMatch(addrCandidate))
                        {
                            cur = FromAddress(m.Groups[2].Value);
                            cur.Categoria = category;
                            cur.Empresa = m.Groups[1].Value.Trim();
                        }
                    }
                    if (pendingNames.Count > 0) cur.Empresa = pendingNames[0];
                    pendingNames.Clear();
                    continue;
                }
                if (IsNoise(raw, s)) continue;

                // nome: se ja temos endereco, comeca outra empresa
                if (cur != null) close();
                if (pendingNames.Count > 0) ign++;
                pendingNames.Clear();
                pendingNames.Add(s);
            }
            close();
            ignored = ign;
            return list;
        }

        // "R. Paraguai, 1135 - Sl 04 - Centro, Cascavel - PR, 85805-017"
        public static AddressRecord FromAddress(string addr)
        {
            var r = new AddressRecord { Original = addr };
            string s = Clean(addr).TrimEnd(',', ' ');
            var cep = CepRx.Match(s);
            if (cep.Success)
            {
                r.CEP = cep.Groups[1].Value + "-" + cep.Groups[2].Value;
                s = (s.Substring(0, cep.Index) + s.Substring(cep.Index + cep.Length));
                s = Regex.Replace(s, @"\bCEP:?\s*", "", RegexOptions.IgnoreCase);
                s = Regex.Replace(s, @"\s*,\s*,", ",").Trim().Trim(',', '-', ' ');
            }
            var parts = s.Split(',').Select(p => p.Trim()).Where(p => p.Length > 0).ToList();

            // cidade - UF (ultima parte com UF)
            for (int i = parts.Count - 1; i >= 0; i--)
            {
                var m = UfRx.Match(parts[i]);
                if (m.Success)
                {
                    r.UF = m.Groups[2].Value;
                    string city = m.Groups[1].Value.Trim();
                    // "Centro - Cascavel - PR" na mesma parte
                    int dash = city.LastIndexOf(" - ");
                    if (dash > 0 && i > 0) { parts.Insert(i, city.Substring(0, dash)); i++; city = city.Substring(dash + 3); }
                    r.Cidade = city;
                    parts.RemoveRange(i, parts.Count - i);
                    break;
                }
                if (parts[i].Length == 2 && parts[i].ToUpper() == parts[i] && Regex.IsMatch(parts[i], "^[A-Z]{2}$"))
                {
                    r.UF = parts[i];
                    if (i > 0) { r.Cidade = parts[i - 1]; parts.RemoveRange(i - 1, parts.Count - i + 1); }
                    else parts.RemoveAt(i);
                    break;
                }
            }

            if (parts.Count == 0) return r;
            // rua [, numero - compl - bairro]
            string street = parts[0];
            string rest = string.Join(", ", parts.Skip(1));
            if (rest.Length == 0 && street.Contains(" - "))
            {
                int d = street.IndexOf(" - ");
                rest = street.Substring(d + 3); street = street.Substring(0, d);
                r.Rua = street;
                // "BR-277 - Presidente": sem numero, o resto e bairro
                var segs0 = rest.Split(new[] { " - " }, StringSplitOptions.None).Select(x => x.Trim()).ToList();
                r.Bairro = segs0.Last();
                if (segs0.Count > 1) r.Complemento = string.Join(" - ", segs0.Take(segs0.Count - 1));
                return r;
            }
            var sn = Regex.Match(street, @"^(.*?\D)\s+(\d+[A-Za-z]?)$");
            if (sn.Success && !Regex.IsMatch(street, @"^(BR|PR|SC|SP|RS|MS)[- ]\d+$", RegexOptions.IgnoreCase) && (rest.Length == 0 || !Regex.IsMatch(rest, @"^\d")))
            {
                street = sn.Groups[1].Value.Trim();
                rest = sn.Groups[2].Value + (rest.Length > 0 ? " - " + rest : "");
            }
            r.Rua = street;
            var segs = rest.Split(new[] { " - " }, StringSplitOptions.None).Select(x => x.Trim()).Where(x => x.Length > 0).ToList();
            if (segs.Count == 0) return r;
            if (Regex.IsMatch(segs[0], @"^(\d+[A-Za-z]?|s/?n|S/?N|km\s*\d+.*)$", RegexOptions.IgnoreCase))
            {
                r.Numero = segs[0]; segs.RemoveAt(0);
            }
            else
            {
                var nm = Regex.Match(segs[0], @"^(\d+[A-Za-z]?)\s+(.+)$");
                if (nm.Success) { r.Numero = nm.Groups[1].Value; segs[0] = nm.Groups[2].Value; }
            }
            if (segs.Count > 0) { r.Bairro = segs.Last(); segs.RemoveAt(segs.Count - 1); }
            r.Complemento = string.Join(" - ", segs);
            return r;
        }

        public static DataTable ToTable(IEnumerable<AddressRecord> recs)
        {
            var dt = new DataTable();
            dt.Columns.Add("Imprimir", typeof(bool));
            foreach (var c in Columns) dt.Columns.Add(c, typeof(string));
            foreach (var r in recs)
                dt.Rows.Add(true, r.Categoria, r.Empresa, r.Rua, r.Numero, r.Complemento, r.Bairro, r.Cidade, r.UF, r.CEP, r.Telefone, r.Original);
            return dt;
        }
    }
}
