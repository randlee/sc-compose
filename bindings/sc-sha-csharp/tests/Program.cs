using System.Reflection;
using System.Runtime.Versioning;
using System.Text.Json;
using ScSha;

var assembly = typeof(ScShaHash).Assembly;
Console.WriteLine("library built for " + assembly.GetCustomAttribute<TargetFrameworkAttribute>()!.FrameworkName);
using var document = JsonDocument.Parse(File.ReadAllText(args[0]));
var vectors = new VectorRunner(document.RootElement);
return vectors.Run();

sealed class VectorRunner(JsonElement root)
{
    private int passed;
    private int failed;

    public int Run()
    {
        RunGroup("hash_cases", Hash);
        RunGroup("composition_cases", Composition);
        RunGroup("item_cases", Item);
        RunGroup("total_cases", Total);
        RunGroup("set_cases", Set);
        if (ScShaHash.EmptySetTotal().Any(value => value != 0))
        {
            failed++;
            Console.WriteLine("FAIL empty total");
        }
        Console.WriteLine($"{passed} passed, {failed} failed");
        return failed == 0 ? 0 : 1;
    }

    private void RunGroup(string name, Func<JsonElement, string> run)
    {
        if (!root.TryGetProperty(name, out var group) || group.ValueKind != JsonValueKind.Array || group.GetArrayLength() == 0)
        {
            failed++;
            Console.WriteLine($"FAIL missing or empty group {name}");
            return;
        }
        foreach (var test in group.EnumerateArray())
        {
            string actual;
            try { actual = run(test); }
            catch (ScShaException error) { actual = ErrorCode(error); }
            catch (Exception error)
            {
                failed++;
                Console.WriteLine($"FAIL {test.GetProperty("name")}: {error}");
                continue;
            }
            var expected = test.TryGetProperty("error_code", out var errorCode)
                ? errorCode.GetString()
                : test.TryGetProperty("sha256", out var sha) ? sha.GetString() : test.GetProperty("total_hex").GetString();
            if (actual == expected) passed++;
            else
            {
                failed++;
                Console.WriteLine($"FAIL {test.GetProperty("name")}: {actual} != {expected}");
            }
        }
    }

    private static string Hash(JsonElement test) => ScShaHash.CalculateHash(Hex(test, "utf8_file_bytes_hex")).Sha256;

    private static string Composition(JsonElement test)
    {
        var manifest = test.GetProperty("manifest");
        var nodes = manifest.GetProperty("nodes").EnumerateArray()
            .Select(node => new ResolvedTemplateNode(Source(node.GetProperty("source")), node.GetProperty("sha256").GetString()!)).ToArray();
        var edges = manifest.GetProperty("edges").EnumerateArray()
            .Select(edge => new ResolvedIncludeEdge(Source(edge.GetProperty("parent")), Source(edge.GetProperty("child")), edge.GetProperty("occurrence").GetUInt32())).ToArray();
        return ScShaHash.CalculateCompositionHash(new ResolvedTemplateManifest(manifest.GetProperty("schema").GetString()!, nodes, edges)).Sha256;
    }

    private static string Item(JsonElement test) => ScShaHash.CalculateItemHash(Fields(test, "fields_hex")).Sha256;

    private static string Total(JsonElement test)
    {
        var total = Hex(test, "start_hex");
        foreach (var step in test.GetProperty("steps").EnumerateArray())
        {
            var item = step.GetProperty("item_sha256").GetString()!;
            total = step.GetProperty("op").GetString() switch
            {
                "add" => ScShaHash.AddToSetTotal(total, item),
                "remove" => ScShaHash.RemoveFromSetTotal(total, item),
                var operation => throw new InvalidDataException($"Unknown operation {operation}")
            };
        }
        return Convert.ToHexStringLower(total);
    }

    private static string Set(JsonElement test) => ScShaHash.CalculateSetHash(Fields(test, "header_hex"), Hex(test, "total_hex")).Sha256;
    private static byte[] Hex(JsonElement value, string key) => Convert.FromHexString(value.GetProperty(key).GetString()!);
    private static byte[][] Fields(JsonElement value, string key) => value.GetProperty(key).EnumerateArray().Select(field => Convert.FromHexString(field.GetString()!)).ToArray();
    private static CanonicalSource Source(JsonElement value) => value.GetProperty("kind").GetString() == "url"
        ? new CanonicalSource.Url(value.GetProperty("value").GetString()!)
        : new CanonicalSource.LocalPath(value.GetProperty("value").GetString()!);

    private static string ErrorCode(ScShaException error) => error switch
    {
        ScShaException.InvalidUtf8 value => value.code,
        ScShaException.InvalidDigest value => value.code,
        ScShaException.InvalidCanonicalSource value => value.code,
        ScShaException.InvalidManifest value => value.code,
        ScShaException.UnsupportedManifestSchema value => value.code,
        ScShaException.DuplicateSource value => value.code,
        ScShaException.UnknownEdgeEndpoint value => value.code,
        _ => throw error
    };
}
