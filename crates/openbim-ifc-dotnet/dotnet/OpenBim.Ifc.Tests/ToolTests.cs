// The tools that take a whole model (#801). The answers are pinned in the
// shared binding core; this checks how they cross into .NET.

using System.Collections.Generic;
using System.Linq;
using System.Text;
using Xunit;

namespace OpenBim.Ifc.Tests;

public class ToolTests
{
    private static Dictionary<string, object?> With(params (string Name, object? Value)[] arguments) =>
        arguments.ToDictionary(argument => argument.Name, argument => argument.Value);

    [Fact]
    public void ADryRunReportsWhatTheRunDoes()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.CascadeIfc4));
        var before = model.Write();
        var by = new[] { 5.0, 1.5, 0.0 };
        var planned = model.RunTool("move", With(("by", by), ("dry_run", true)));
        Assert.False(planned.Report.Applied);
        Assert.Empty(planned.Files);
        Assert.Equal(before, model.Write());
        var done = model.RunTool("move", With(("by", by)));
        Assert.True(done.Report.Applied);
        Assert.Equal(planned.Report.Changes, done.Report.Changes);
        Assert.NotEqual(before, model.Write());
    }

    [Fact]
    public void FilesAndOtherModelsCross()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.CascadeIfc4));
        var split = model.RunTool("split");
        Assert.Equal(split.Report.Files, split.Files.Keys);
        using var part = IfcModel.Parse(split.Files.Values.First());
        Assert.Equal("merge", part.RunTool("merge", other: model).Report.Tool);

        var table = Encoding.UTF8.GetBytes("Index,Name,Unit,Quantity,Value\n1,Transport,h,2.5,80\n");
        var made = model.RunTool("import-costs", With(("name", "Estimate")), table);
        var cost = model.RunTool("cost", With(("item", made.Report.Changes[0].Entities[0])));
        Assert.Equal(200.0, cost.Report.Values.Last().Amount);
        Assert.Equal(15, model.RunTool("export-cobie", With(("format", "csv"))).Files.Count);
    }

    [Theory]
    [InlineData("fly", null, "invalid-value")]
    [InlineData("move", "speed", "invalid-value")]
    [InlineData("extract", "include", "invalid-selector")]
    [InlineData("export-costs", null, "invalid-model")]
    public void RefusalsHaveTheirCode(string tool, string? argument, string code)
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.CascadeIfc4));
        var arguments = argument is null ? null : With((argument, "!!"));
        var refused = Assert.Throws<IfcException>(() => model.RunTool(tool, arguments));
        Assert.Equal(code, refused.Code);
    }
}
