using System.Globalization;
using LibreHardwareMonitor.Hardware;

using var computer = new Computer { IsCpuEnabled = true };
try
{
    computer.Open();
    var visitor = new UpdateVisitor();
    while (true)
    {
        try
        {
            computer.Accept(visitor);
            var cpu = computer.Hardware.FirstOrDefault(h => h.HardwareType == HardwareType.Cpu);
            var sensors = cpu is null ? new List<ISensor>() : EnumerateSensors(cpu).ToList();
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
                Console.WriteLine(package.Value.ToString("F1", CultureInfo.InvariantCulture) + "|" + Clean(package.Sensor.Name));
            }
            else
            {
                var cores = temperatures.Where(x =>
                    x.Sensor.Name.Contains("Core", StringComparison.OrdinalIgnoreCase)).ToList();
                if (cores.Count > 0)
                {
                    var average = cores.Average(x => x.Value);
                    Console.WriteLine(average.ToString("F1", CultureInfo.InvariantCulture) + "|Core average");
                }
                else
                {
                    Console.WriteLine("NONE");
                }
            }
        }
        catch
        {
            Console.WriteLine("NONE");
        }

        Console.Out.Flush();
        Thread.Sleep(1000);
    }
}
catch
{
    while (true)
    {
        Console.WriteLine("NONE");
        Console.Out.Flush();
        Thread.Sleep(1000);
    }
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
