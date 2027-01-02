using System.Globalization;
using LibreHardwareMonitor.Hardware;

var logPath = Path.Combine(Path.GetTempPath(), "GTS-SensorBridge.log");
void Log(string message)
{
    try { File.AppendAllText(logPath, $"[{DateTime.Now:yyyy-MM-dd HH:mm:ss}] {message}{Environment.NewLine}"); }
    catch { }
}

var computer = new Computer { IsCpuEnabled = true };
try
{
    Log("Sensor bridge starting; CPU monitoring enabled.");
    computer.Open();
    var visitor = new UpdateVisitor();
    var missingLogged = false;
    while (true)
    {
        try
        {
            computer.Accept(visitor);
            var cpu = computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.Cpu);
            if (cpu is null)
            {
                if (!missingLogged) { Log("LibreHardwareMonitor did not expose a CPU hardware node."); missingLogged = true; }
                Console.WriteLine("NONE");
            }
            else
            {
                var sensors = EnumerateSensors(cpu).ToList();
                var temperatures = sensors
                    .Where(s => s.SensorType == SensorType.Temperature && s.Value.HasValue)
                    .Select(s => new { Sensor = s, Value = (double)s.Value!.Value })
                    .Where(x => double.IsFinite(x.Value) && x.Value >= -10 && x.Value <= 150)
                    .ToList();

                var package = temperatures.FirstOrDefault(x =>
                    x.Sensor.Name.Contains("Package", StringComparison.OrdinalIgnoreCase) ||
                    x.Sensor.Name.Contains("Tctl", StringComparison.OrdinalIgnoreCase) ||
                    x.Sensor.Name.Contains("Tdie", StringComparison.OrdinalIgnoreCase));

                if (package is not null)
                {
                    missingLogged = false;
                    Console.WriteLine(package.Value.ToString("F1", CultureInfo.InvariantCulture) + "|" + Clean(package.Sensor.Name));
                }
                else
                {
                    var cores = temperatures.Where(x =>
                        x.Sensor.Name.Contains("Core", StringComparison.OrdinalIgnoreCase)).ToList();
                    if (cores.Count > 0)
                    {
                        missingLogged = false;
                        Console.WriteLine(cores.Average(x => x.Value).ToString("F1", CultureInfo.InvariantCulture) + "|Core average");
                    }
                    else
                    {
                        if (!missingLogged)
                        {
                            var sensorNames = string.Join(", ", sensors.Select(s => $"{s.SensorType}:{s.Name}").Take(30));
                            Log($"CPU node found, but no readable CPU temperature sensors. Sensors: {sensorNames}");
                            missingLogged = true;
                        }
                        Console.WriteLine("NONE");
                    }
                }
            }
        }
        catch (Exception ex)
        {
            Log($"Sensor polling error: {ex.GetType().Name}: {ex.Message}");
            Console.WriteLine("NONE");
        }

        Console.Out.Flush();
        Thread.Sleep(1000);
    }
}
catch (Exception ex)
{
    Log($"Sensor bridge initialization failed: {ex.GetType().Name}: {ex.Message}");
    while (true)
    {
        Console.WriteLine("NONE");
        Console.Out.Flush();
        Thread.Sleep(1000);
    }
}
finally
{
    try { computer.Close(); } catch { }
}

static IEnumerable<ISensor> EnumerateSensors(IHardware hardware)
{
    foreach (var sensor in hardware.Sensors)
        yield return sensor;
    foreach (var child in hardware.SubHardware)
        foreach (var sensor in EnumerateSensors(child))
            yield return sensor;
}

static string Clean(string value) => value.Replace("|", "/").Replace("\r", " ").Replace("\n", " ");

sealed class UpdateVisitor : IVisitor
{
    public void VisitComputer(IComputer computer) => computer.Traverse(this);
    public void VisitHardware(IHardware hardware)
    {
        hardware.Update();
        foreach (var child in hardware.SubHardware)
            child.Accept(this);
    }
    public void VisitSensor(ISensor sensor) { }
    public void VisitParameter(IParameter parameter) { }
}
