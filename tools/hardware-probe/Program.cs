using System.Diagnostics;
using System.Security.Principal;
using System.Text.Json;
using LibreHardwareMonitor.Hardware;

// Manual feasibility probe only. Not launched or distributed by Aether.
// No control operations, installer, server, background service or elevation.
internal static class Program
{
    private const int MaxDevices = 128;
    private const int MaxSensors = 1024;
    private const int MaxDepth = 8;
    private static readonly JsonSerializerOptions Json = new(JsonSerializerDefaults.Web)
    {
        WriteIndented = true
    };

    private static readonly HashSet<string> Categories = new(StringComparer.Ordinal)
    {
        "--cpu", "--gpu", "--storage", "--motherboard"
    };

    private sealed record Reading(
        int Device,
        string HardwareType,
        string SensorName,
        string Kind,
        string Unit,
        float? Value);

    private sealed record ProbeReport(
        int SchemaVersion,
        string Provider,
        string RequestedPackageVersion,
        bool Elevated,
        string[] RequestedCategories,
        string Status,
        long ElapsedMs,
        int DeviceCount,
        int FailedDeviceOperations,
        bool Truncated,
        IReadOnlyList<Reading> Readings);

    private static int Main(string[] args)
    {
        if (args is ["--self-test"])
            return SelfTest();

        if (args.Any(arg => !Categories.Contains(arg)))
        {
            Console.Error.WriteLine("Usage: HardwareProbe [--cpu] [--gpu] [--storage] [--motherboard]");
            Console.Error.WriteLine("Default: --cpu. Run --self-test for pure formatting and normalization checks.");
            return 2;
        }

        if (!OperatingSystem.IsWindows())
        {
            Console.Error.WriteLine("Hardware probing requires Windows.");
            return 2;
        }

        // Every additional category is explicit. No network, memory, fan
        // controller, PSU, battery or external power-monitor groups enabled.
        var requested = args.Length == 0
            ? new HashSet<string>(StringComparer.Ordinal) { "--cpu" }
            : args.ToHashSet(StringComparer.Ordinal);

        using var identity = WindowsIdentity.GetCurrent();
        var elevated = new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator);
        var computer = new Computer
        {
            IsCpuEnabled = requested.Contains("--cpu"),
            IsGpuEnabled = requested.Contains("--gpu"),
            IsStorageEnabled = requested.Contains("--storage"),
            IsMotherboardEnabled = requested.Contains("--motherboard"),
            IsControllerEnabled = false,
            IsPowerMonitorEnabled = false,
            IsPsuEnabled = false,
            IsBatteryEnabled = false,
            IsMemoryEnabled = false,
            IsNetworkEnabled = false
        };

        var watch = Stopwatch.StartNew();
        var readings = new List<Reading>();
        var status = "complete";
        var devices = 0;
        var failures = 0;
        var truncated = false;
        try
        {
            computer.Open();

            // Warm up rate-based sensors; do not retain or export history.
            Traverse(computer.Hardware, null, ref devices, ref failures, ref truncated);
            Thread.Sleep(1000);
            devices = 0;
            Traverse(computer.Hardware, readings, ref devices, ref failures, ref truncated);

            if (failures != 0 || truncated)
                status = "partial";
            else if (!readings.Any(reading => reading.Value.HasValue))
                status = "unavailable";
        }
        catch (Exception)
        {
            // Do not dump provider exception text: it can contain device paths.
            status = "failed";
            readings.Clear();
            failures++;
        }
        finally
        {
            try
            {
                computer.Close();
            }
            catch (Exception)
            {
                status = "failed";
                failures++;
            }
        }

        var report = new ProbeReport(
            1, "LibreHardwareMonitor", "0.9.6", elevated,
            requested.OrderBy(x => x, StringComparer.Ordinal).ToArray(),
            status, watch.ElapsedMilliseconds, devices, failures, truncated, readings);
        Console.WriteLine(JsonSerializer.Serialize(report, Json));
        return status == "failed" ? 1 : 0;
    }

    private static void Traverse(
        IEnumerable<IHardware> roots,
        List<Reading>? readings,
        ref int devices,
        ref int failures,
        ref bool truncated)
    {
        foreach (var hardware in roots)
        {
            if (devices >= MaxDevices)
            {
                truncated = true;
                break;
            }
            Visit(hardware, 0, readings, ref devices, ref failures, ref truncated);
        }
    }

    private static void Visit(
        IHardware hardware,
        int depth,
        List<Reading>? readings,
        ref int devices,
        ref int failures,
        ref bool truncated)
    {
        if (depth >= MaxDepth || devices >= MaxDevices)
        {
            truncated = true;
            return;
        }

        int device = ++devices;
        try
        {
            hardware.Update();
            if (readings is not null)
            {
                foreach (var sensor in hardware.Sensors)
                {
                    if (readings.Count >= MaxSensors)
                    {
                        truncated = true;
                        break;
                    }
                    var unit = Unit(sensor.SensorType);
                    if (unit is null)
                        continue;

                    // Preserve sensor semantics. Do not silently call every
                    // CPU temperature a package reading or select maxima.
                    readings.Add(new Reading(
                        device,
                        hardware.HardwareType.ToString(),
                        CleanLabel(sensor.Name),
                        sensor.SensorType.ToString(),
                        unit,
                        Finite(sensor.Value)));
                }
            }
        }
        catch (Exception)
        {
            failures++;
        }

        try
        {
            foreach (var child in hardware.SubHardware)
            {
                if (devices >= MaxDevices)
                {
                    truncated = true;
                    break;
                }
                Visit(child, depth + 1, readings, ref devices, ref failures, ref truncated);
            }
        }
        catch (Exception)
        {
            failures++;
        }
    }

    private static string? Unit(SensorType type) => type switch
    {
        SensorType.Temperature => "C",
        SensorType.Clock => "MHz",
        SensorType.Power => "W",
        SensorType.Fan => "RPM",
        SensorType.Voltage => "V",
        SensorType.Current => "A",
        _ => null
    };

    private static float? Finite(float? value) =>
        value is float number && float.IsFinite(number) ? number : null;

    private static string CleanLabel(string label) =>
        new(label.Where(c => !char.IsControl(c)).Take(128).ToArray());

    private static int SelfTest()
    {
        // Does not instantiate Computer or access hardware.
        if (Finite(null) is not null ||
            Finite(float.NaN) is not null ||
            Finite(float.PositiveInfinity) is not null ||
            Finite(0) != 0 ||
            Unit(SensorType.Clock) != "MHz" ||
            Unit(SensorType.Temperature) != "C" ||
            Unit(SensorType.Control) is not null ||
            CleanLabel("CPU\nPackage") != "CPUPackage" ||
            CleanLabel(new string('x', 200)).Length != 128)
        {
            Console.Error.WriteLine("Self-test failed.");
            return 1;
        }
        Console.WriteLine("Self-test passed (9 checks; no hardware opened).");
        return 0;
    }
}
