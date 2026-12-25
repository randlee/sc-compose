using System.Reflection; using System.Runtime.Versioning; using System.Text.Json; using ScSha;
var asm = typeof(ScShaHash).Assembly;
Console.WriteLine("library built for " + asm.GetCustomAttribute<TargetFrameworkAttribute>()!.FrameworkName);
var d = JsonDocument.Parse(File.ReadAllText(args[0])).RootElement; int pass = 0, fail = 0;
static CanonicalSource Src(JsonElement e) => e.GetProperty("kind").GetString() == "url" ? new CanonicalSource.Url(e.GetProperty("value").GetString()!) : new CanonicalSource.LocalPath(e.GetProperty("value").GetString()!);
static string Code(ScShaException e) => e switch { ScShaException.InvalidUtf8 x => x.code, ScShaException.InvalidDigest x => x.code, ScShaException.InvalidCanonicalSource x => x.code, ScShaException.InvalidManifest x => x.code, ScShaException.UnsupportedManifestSchema x => x.code, ScShaException.DuplicateSource x => x.code, ScShaException.UnknownEdgeEndpoint x => x.code, _ => throw e };
void Check(JsonElement c, Func<string> f) {
  string got; try { got = f(); } catch (ScShaException e) { got = Code(e); }
  var want = c.TryGetProperty("sha256", out var s) || c.TryGetProperty("total_hex", out s) && !c.TryGetProperty("error_code", out _) ? s.GetString() : c.GetProperty("error_code").GetString();
  if (got == want) pass++; else { fail++; Console.WriteLine($"FAIL {c.GetProperty("name")}: {got} != {want}"); } }
foreach (var c in d.GetProperty("hash_cases").EnumerateArray()) Check(c, () => ScShaHash.CalculateHash(Convert.FromHexString(c.GetProperty("utf8_file_bytes_hex").GetString()!)).Sha256);
foreach (var c in d.GetProperty("composition_cases").EnumerateArray()) Check(c, () => { var m = c.GetProperty("manifest");
  return ScShaHash.CalculateCompositionHash(new ResolvedTemplateManifest(m.GetProperty("schema").GetString()!,
    m.GetProperty("nodes").EnumerateArray().Select(n => new ResolvedTemplateNode(Src(n.GetProperty("source")), n.GetProperty("sha256").GetString()!)).ToArray(),
    m.GetProperty("edges").EnumerateArray().Select(e => new ResolvedIncludeEdge(Src(e.GetProperty("parent")), Src(e.GetProperty("child")), e.GetProperty("occurrence").GetUInt32())).ToArray())).Sha256; });
byte[] Hex(JsonElement c, string k) => Convert.FromHexString(c.GetProperty(k).GetString()!);
byte[][] Many(JsonElement c, string k) => c.GetProperty(k).EnumerateArray().Select(x => Convert.FromHexString(x.GetString()!)).ToArray();
foreach (var c in d.GetProperty("item_cases").EnumerateArray()) Check(c, () => ScShaHash.CalculateItemHash(Many(c, "fields_hex")).Sha256);
foreach (var c in d.GetProperty("total_cases").EnumerateArray()) Check(c, () => { var t = Hex(c, "start_hex");
  foreach (var o in c.GetProperty("steps").EnumerateArray()) { var i = o.GetProperty("item_sha256").GetString()!; t = o.GetProperty("op").GetString() == "add" ? ScShaHash.AddToSetTotal(t, i) : ScShaHash.RemoveFromSetTotal(t, i); }
  return Convert.ToHexStringLower(t); });
foreach (var c in d.GetProperty("set_cases").EnumerateArray()) Check(c, () => ScShaHash.CalculateSetHash(Many(c, "header_hex"), Hex(c, "total_hex")).Sha256);
if (ScShaHash.EmptySetTotal().Any(b => b != 0)) { fail++; Console.WriteLine("FAIL empty total"); }
Console.WriteLine($"{pass} passed, {fail} failed"); return fail;
