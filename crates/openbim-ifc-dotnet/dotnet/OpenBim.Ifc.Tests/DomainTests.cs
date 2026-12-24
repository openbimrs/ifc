// The domain views (#123): records cross as tapes and decode into C#
// records with the shared codes, as smoke.c's `domains()` checks them.

using System.Linq;
using Xunit;

namespace OpenBim.Ifc.Tests;

public class DomainTests
{
    [Fact]
    public void DomainViews()
    {
        var data = Fixtures.Bytes(Fixtures.Domain);
        // docs:snippet dotnet-domain-views
        using var model = IfcModel.Parse(data);
        var wall = model.IdsOfType("IfcWall").Single();

        // Property sets: the wall's own first, then its type's; values typed.
        foreach (var set in model.PropertySets(wall))
        {
            foreach (var property in set.Properties)
            {
                System.Console.WriteLine($"{set.Name}.{property.Name} = {property.Value}");
                // Pset_WallCommon.IsExternal = IFCBOOLEAN(.T.)
            }
        }

        var material = model.Material(wall); // MaterialAssignment { Kind = "layer-set", Layers = [...] }
        var tree = model.SpatialTree(); // SpatialTree { Nodes = [...] }
        var classes = model.Classifications(wall); // [Classification { Identification = ... }]
        // docs:end

        Assert.Equal("layer-set", material!.Kind);
        Assert.Empty(tree.Nodes);
        Assert.Empty(classes);
    }

    [Fact]
    public void PropertySetsAreInheritedFromTheType()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.Domain));
        var set = Assert.Single(model.PropertySets(3));
        Assert.Equal(30UL, set.Id);
        Assert.Equal("3ZvctVUKr0kugbFTf53O9L", set.GlobalId);
        Assert.Equal("Pset_WallCommon", set.Name);
        Assert.Equal("IFCPROPERTYSET", set.TypeName);
        Assert.Equal("type", set.Source);
        Assert.Equal(2UL, set.SourceId);

        var property = Assert.Single(set.Properties);
        Assert.Equal(31UL, property.Id);
        Assert.Equal("IsExternal", property.Name);
        Assert.Equal("value", property.Kind);
        Assert.Equal(new Value.Typed("IFCBOOLEAN", new Value.Bool(true)), property.Value);
        Assert.Null(property.Enumeration);
        Assert.Empty(property.Members);

        // Equal snapshots compare equal, lists included.
        Assert.Equal(set, model.PropertySets(3).Single());
    }

    [Fact]
    public void ManyObjectsAnswerAsOneObjectEach()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.Domain));
        // docs:snippet dotnet-property-sets-many
        var every = model.PropertySetsMany(); // every object definition, one pass
        foreach (var answer in model.PropertySetsMany(new ulong[] { 3, 20 }))
        {
            // Refusal: the code and message PropertySets(answer.Object) would throw.
            System.Console.WriteLine($"#{answer.Object}: {answer.Refusal?.Code ?? answer.Sets.Count + " set(s)"}");
        }
        // docs:end

        Assert.Equal(new ulong[] { 2, 3 }, every.Select(answer => answer.Object));
        var many = model.PropertySetsMany(new ulong[] { 3, 20, 99 });
        Assert.Equal(model.PropertySets(3).ToList(), many[0].Sets.ToList());
        Assert.Null(many[0].Refusal);
        Assert.Equal("wrong-entity-type", many[1].Refusal!.Code);
        Assert.Empty(many[1].Sets);
        var missing = Assert.Throws<IfcException>(() => model.PropertySets(99));
        Assert.Equal(new PropertyRefusal(missing.Code, missing.Message), many[2].Refusal);
        Assert.Empty(model.PropertySetsMany(System.Array.Empty<ulong>()));
    }

    [Fact]
    public void TheMaterialIsTheTypesLayerSet()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.Domain));
        var material = model.Material(3)!;
        Assert.Equal(26UL, material.Relationship);
        Assert.Equal("type", material.Source);
        Assert.Equal(2UL, material.TypeObject);
        Assert.Equal(24UL, material.Set);
        Assert.Equal("WT-200", material.Name);
        var layer = Assert.Single(material.Layers);
        Assert.Equal(0.2, layer.Thickness, 12);
        Assert.Equal("Concrete", layer.Material!.Name);
        Assert.Equal(new Value.Unknown(), layer.IsVentilated);
        Assert.Null(model.Material(20));
    }

    [Fact]
    public void TheOtherViewsAnswerOnAnEmptyModel()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.Domain));
        var tree = model.SpatialTree();
        Assert.Equal("IFC4_ADD2_TC1", tree.Release);
        var systems = model.Systems();
        Assert.Empty(systems.Systems);
        Assert.Empty(systems.Anomalies);
        var cost = model.Cost();
        Assert.Empty(cost.Items);
        Assert.Empty(model.Georeferencing());
        Assert.Empty(model.Classifications(3));
    }

    [Fact]
    public void TheUnitOfAMeasureResolvesToSi()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.Domain));
        var error = Assert.Throws<IfcException>(() => model.ResolveUnit("IFCLABEL"));
        Assert.Equal("invalid-value", error.Code);
        var ratio = model.ResolveUnit("IFCRATIOMEASURE");
        Assert.Null(ratio.Unit);
        Assert.Equal(7, ratio.Dimensions.Count);
        Assert.All(ratio.Dimensions, exponent => Assert.Equal(0L, exponent));
        Assert.Equal(1.0, ratio.Scale);
    }

    [Fact]
    public void ViewsRefuseWithTheSharedCodes()
    {
        // IFC2X3 is read through ePSet_MapConversion (#451): none here, so
        // an empty list. IFC4X1 has no verified layout and stays refused.
        using var model = IfcModel.Parse(Fixtures.Bytes(Fixtures.Ifc2x3));
        Assert.Empty(model.Georeferencing());
        using var ifc4x1 = IfcModel.Parse(Fixtures.Bytes(Fixtures.Ifc2x3.Replace("'IFC2X3'", "'IFC4X1'")));
        var error = Assert.Throws<IfcException>(() => ifc4x1.Georeferencing());
        Assert.Equal("unsupported-schema", error.Code);
        Assert.Equal(IfcStatus.UnsupportedSchema, error.Status);
        Assert.Equal("missing-entity", Assert.Throws<IfcException>(() => model.PropertySets(99)).Code);

        using var domain = IfcModel.Parse(Fixtures.Bytes(Fixtures.Domain));
        Assert.Equal("wrong-entity-type", Assert.Throws<IfcException>(() => domain.PropertySets(20)).Code);
    }

    /// <summary>test/fixtures/synthetic-schedule/schedule_ifc4.ifc (#491).</summary>
    private const string ScheduleIfc4 =
        "ISO-10303-21;\n"
        + "HEADER;\n"
        + "FILE_DESCRIPTION(('openbimrs/ifc #491: synthetic work schedule fixture, AGPL-3.0-or-later'),'2;1');\n"
        + "FILE_NAME('schedule_ifc4.ifc','1970-01-01T00:00:00',(''),(''),'hand-authored','hand-authored','');\n"
        + "FILE_SCHEMA(('IFC4'));\n"
        + "ENDSEC;\n"
        + "DATA;\n"
        + "#1=IFCPROJECT('3Sched00000000000000$1',$,'Schedule',$,$,$,$,(#3),#2);\n"
        + "#2=IFCUNITASSIGNMENT((#4));\n"
        + "#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#5,$);\n"
        + "#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n"
        + "#5=IFCAXIS2PLACEMENT3D(#6,$,$);\n"
        + "#6=IFCCARTESIANPOINT((0.,0.,0.));\n"
        + "#10=IFCWORKSCHEDULE('3Sched0000000000000010',$,'Shell',$,$,'S-1','2027-01-04T08:00:00',$,'Planning','P20D',$,'2027-01-04T00:00:00','2027-01-29T00:00:00',.PLANNED.);\n"
        + "#11=IFCRELASSIGNSTOCONTROL('3Sched0000000000000011',$,$,$,(#20,#21,#24,#25),$,#10);\n"
        + "#20=IFCTASK('3Sched0000000000000020',$,'Excavate',$,$,'1',$,$,$,.F.,1,#30,.CONSTRUCTION.);\n"
        + "#21=IFCTASK('3Sched0000000000000021',$,'Structure',$,$,'2',$,$,$,.F.,$,$,.CONSTRUCTION.);\n"
        + "#22=IFCTASK('3Sched0000000000000022',$,'Walls',$,$,'2.1',$,$,$,.F.,$,#32,.CONSTRUCTION.);\n"
        + "#23=IFCTASK('3Sched0000000000000023',$,'Slab',$,$,'2.2',$,$,$,.F.,$,#33,.CONSTRUCTION.);\n"
        + "#24=IFCTASK('3Sched0000000000000024',$,'Order windows',$,$,'3',$,$,$,.F.,$,#34,.LOGISTIC.);\n"
        + "#25=IFCTASK('3Sched0000000000000025',$,'Shell done',$,$,'4',$,$,$,.T.,$,$,$);\n"
        + "#26=IFCRELNESTS('3Sched0000000000000026',$,$,$,#21,(#22,#23));\n"
        + "#30=IFCTASKTIME($,$,$,.WORKTIME.,'P5D','2027-01-04T08:00:00','2027-01-08T17:00:00',$,$,$,$,$,$,.T.,$,$,$,$,$,0.4);\n"
        + "#32=IFCTASKTIME($,$,$,.WORKTIME.,'P4D',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$);\n"
        + "#33=IFCTASKTIME($,$,$,.WORKTIME.,'P2D',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$);\n"
        + "#34=IFCTASKTIME($,$,$,.WORKTIME.,'P3D',$,$,$,$,$,$,$,$,$,$,$,$,$,$,$);\n"
        + "#40=IFCRELSEQUENCE('3Sched0000000000000040',$,$,$,#20,#22,$,.FINISH_START.,$);\n"
        + "#41=IFCRELSEQUENCE('3Sched0000000000000041',$,$,$,#22,#23,#44,.FINISH_START.,$);\n"
        + "#42=IFCRELSEQUENCE('3Sched0000000000000042',$,$,$,#23,#25,$,.FINISH_START.,$);\n"
        + "#43=IFCRELSEQUENCE('3Sched0000000000000043',$,$,$,#24,#25,$,.FINISH_START.,$);\n"
        + "#44=IFCLAGTIME('Curing',$,$,IFCDURATION('P1D'),.WORKTIME.);\n"
        + "#50=IFCWORKCALENDAR('3Sched0000000000000050',$,'Five days',$,$,'C-1',(#51),(#52),.FIRSTSHIFT.);\n"
        + "#51=IFCWORKTIME('Week',$,$,#53,'2027-01-01',$);\n"
        + "#52=IFCWORKTIME('Epiphany',$,$,$,'2027-01-06','2027-01-06');\n"
        + "#53=IFCRECURRENCEPATTERN(.WEEKLY.,$,(1,2,3,4,5),$,$,$,$,(#54,#55));\n"
        + "#54=IFCTIMEPERIOD('08:00:00','12:00:00');\n"
        + "#55=IFCTIMEPERIOD('13:00:00','17:00:00');\n"
        + "#56=IFCRELASSIGNSTOCONTROL('3Sched0000000000000056',$,$,$,(#10),$,#50);\n"
        + "#60=IFCEVENT('3Sched0000000000000060',$,'Permit',$,$,'E-1',$,.STARTEVENT.,.EVENTRULE.,$,#61);\n"
        + "#61=IFCEVENTTIME($,$,$,$,$,$,'2027-01-04T08:00:00');\n"
        + "ENDSEC;\n"
        + "END-ISO-10303-21;\n";

    [Fact]
    public void SchedulesWorkingDaysAndTheCriticalPath()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(ScheduleIfc4));
        var schedule = model.Schedule();
        Assert.Equal(new ulong[] { 20, 21, 24, 25 }, Assert.Single(schedule.Controls).Tasks);
        var excavate = schedule.Tasks.Single(task => task.Id == 20);
        var time = Assert.Single(excavate.Times);
        Assert.Equal(new Value.Text("P5D"), time.ScheduleDuration);
        Assert.IsType<Value.Null>(time.EarlyStart);
        Assert.Equal((true, 0.4), (time.IsCritical, time.Completion));
        var calendar = Assert.Single(schedule.Calendars);
        Assert.Equal(new long[] { 1, 2, 3, 4, 5 }, Assert.Single(calendar.WorkingTimes).Recurrence!.Weekdays);

        Assert.Equal(5, model.WorkingDays(calendar.Id, "2027-01-04", "2027-01-11").Count);
        Assert.Equal("2027-01-07", model.OffsetWorkingDays(calendar.Id, "2027-01-05", 1));
        var plan = model.CriticalPath("2027-01-04", 10);
        Assert.Equal("2027-01-20", plan.Finish);
        // The calendar is the schedule's: without it every day is worked.
        Assert.Equal("2027-01-15", model.CriticalPath("2027-01-04").Finish);
        var windows = plan.Tasks.Single(task => task.Task == 24);
        Assert.Equal((false, 9L), (windows.IsCritical, windows.TotalFloat));
        Assert.Equal("invalid-value", Assert.Throws<IfcException>(() => model.CriticalPath("soon")).Code);
    }

    /// <summary>test/fixtures/synthetic-governance/governance_ifc4.ifc (#491).</summary>
    private const string GovernanceIfc4 =
        "ISO-10303-21;\n"
        + "HEADER;\n"
        + "FILE_DESCRIPTION(('openbimrs/ifc #491: synthetic approvals, constraints and controls fixture, AGPL-3.0-or-later'),'2;1');\n"
        + "FILE_NAME('governance_ifc4.ifc','1970-01-01T00:00:00',(''),(''),'hand-authored','hand-authored','');\n"
        + "FILE_SCHEMA(('IFC4'));\n"
        + "ENDSEC;\n"
        + "DATA;\n"
        + "#1=IFCPROJECT('3Gover0000000000000001',$,'Governance',$,$,$,$,(#3),#2);\n"
        + "#2=IFCUNITASSIGNMENT((#4));\n"
        + "#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#5,$);\n"
        + "#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n"
        + "#5=IFCAXIS2PLACEMENT3D(#6,$,$);\n"
        + "#6=IFCCARTESIANPOINT((0.,0.,0.));\n"
        + "#7=IFCORGANIZATION($,'Building authority',$,$,$);\n"
        + "#8=IFCPERSON($,'Architect',$,$,$,$,$,$);\n"
        + "#10=IFCWALL('3Gover0000000000000010',$,'North',$,$,$,$,$,$);\n"
        + "#11=IFCWALL('3Gover0000000000000011',$,'South',$,$,$,$,$,$);\n"
        + "#12=IFCPROPERTYSINGLEVALUE('FireRating',$,IFCLABEL('F90'),$);\n"
        + "#20=IFCAPPROVAL('A-1','Fire concept','Checked on site','2027-02-01T09:00:00','Approved','Authority','with conditions',#8,#7);\n"
        + "#21=IFCAPPROVAL('A-2','Facade',$,$,'Requested',$,$,$,$);\n"
        + "#22=IFCRELASSOCIATESAPPROVAL('3Gover0000000000000022',$,$,$,(#10,#11),#20);\n"
        + "#23=IFCRESOURCEAPPROVALRELATIONSHIP($,$,(#12),#20);\n"
        + "#24=IFCAPPROVALRELATIONSHIP($,$,#20,(#21));\n"
        + "#30=IFCMETRIC('Width','At most',.HARD.,'Contract',#7,'2027-01-15T00:00:00',$,.LESSTHANOREQUALTO.,'Brief',IFCPOSITIVELENGTHMEASURE(0.4),$);\n"
        + "#31=IFCMETRIC('Finish',$,.ADVISORY.,$,$,$,$,.EQUALTO.,$,IFCLABEL('Plaster'),#34);\n"
        + "#32=IFCOBJECTIVE('Wall quality',$,.USERDEFINED.,$,$,$,'Preferred',(#31,#30),.LOGICALAND.,.DESIGNINTENT.,$);\n"
        + "#33=IFCRELASSOCIATESCONSTRAINT('3Gover0000000000000033',$,$,$,(#10),'Design',#32);\n"
        + "#34=IFCREFERENCE('IfcWall','Name',$,$,$);\n"
        + "#35=IFCRESOURCECONSTRAINTRELATIONSHIP($,$,#30,(#12));\n"
        + "#40=IFCPERMIT('3Gover0000000000000040',$,'Building permit',$,$,'P-7',.BUILDING.,'Granted','Without the garage');\n"
        + "#41=IFCPROJECTORDER('3Gover0000000000000041',$,'Repair',$,$,'O-1',.MAINTENANCEWORKORDER.,'Open',$);\n"
        + "#42=IFCRELASSIGNSTOCONTROL('3Gover0000000000000042',$,$,$,(#11,#10),$,#41);\n"
        + "ENDSEC;\n"
        + "END-ISO-10303-21;\n";

    [Fact]
    public void ApprovalsConstraintsAndControls()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(GovernanceIfc4));
        var approvals = model.Approvals();
        Assert.Equal(new ulong[] { 10, 11 }, approvals[0].Objects);
        Assert.Equal(new Value.Text("2027-02-01T09:00:00"), approvals[0].TimeOfApproval);
        Assert.IsType<Value.Null>(approvals[1].TimeOfApproval);
        var constraints = model.Constraints();
        Assert.Equal("LESSTHANOREQUALTO", constraints[0].Benchmark);
        Assert.IsType<Value.Typed>(constraints[0].DataValue);
        Assert.Equal(new ulong[] { 31, 30 }, constraints[2].BenchmarkValues);
        var controls = model.Controls();
        Assert.Equal("P-7", controls[0].Identification);
        Assert.Equal(new ulong[] { 11, 10 }, controls[1].Objects);
    }

    /// <summary>test/fixtures/synthetic-resources/resources_ifc4.ifc (#491).</summary>
    private const string ResourcesIfc4 =
        "ISO-10303-21;\n"
        + "HEADER;\n"
        + "FILE_DESCRIPTION(('openbimrs/ifc #491: synthetic construction resources fixture, AGPL-3.0-or-later'),'2;1');\n"
        + "FILE_NAME('resources_ifc4.ifc','1970-01-01T00:00:00',(''),(''),'hand-authored','hand-authored','');\n"
        + "FILE_SCHEMA(('IFC4'));\n"
        + "ENDSEC;\n"
        + "DATA;\n"
        + "#1=IFCPROJECT('3Resou0000000000000001',$,'Resources',$,$,$,$,(#3),#2);\n"
        + "#2=IFCUNITASSIGNMENT((#4));\n"
        + "#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#5,$);\n"
        + "#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n"
        + "#5=IFCAXIS2PLACEMENT3D(#6,$,$);\n"
        + "#6=IFCCARTESIANPOINT((0.,0.,0.));\n"
        + "#7=IFCPERSON($,'Foreman',$,$,$,$,$,$);\n"
        + "#8=IFCORGANIZATION($,'Contractor',$,$,$);\n"
        + "#10=IFCTASK('3Resou0000000000000010',$,'Walls',$,$,'1',$,$,$,.F.,$,$,$);\n"
        + "#11=IFCFURNITURE('3Resou0000000000000011',$,'Chair',$,$,$,$,$,$);\n"
        + "#20=IFCCREWRESOURCE('3Resou0000000000000020',$,'Masons',$,$,'C-1',$,$,$,$,.SITE.);\n"
        + "#21=IFCLABORRESOURCE('3Resou0000000000000021',$,'Mason',$,$,'L-1','Two of them',#30,(#31),#32,.MASONRY.);\n"
        + "#22=IFCCONSTRUCTIONEQUIPMENTRESOURCE('3Resou0000000000000022',$,'Mixer',$,$,'E-1',$,$,$,$,$);\n"
        + "#23=IFCRELNESTS('3Resou0000000000000023',$,$,$,#20,(#22,#21));\n"
        + "#24=IFCRELASSIGNSTORESOURCE('3Resou0000000000000024',$,$,$,(#10),$,#20);\n"
        + "#30=IFCRESOURCETIME($,$,$,'PT64H',2.,'2027-01-12T08:00:00','2027-01-15T17:00:00',$,$,.F.,$,'PT16H',2.,$,$,'PT48H',2.,0.25);\n"
        + "#31=IFCAPPLIEDVALUE('Rate',$,IFCMONETARYMEASURE(45.),$,$,$,$,$,$,$);\n"
        + "#32=IFCQUANTITYTIME('Hours',$,$,230400.,$);\n"
        + "#40=IFCINVENTORY('3Resou0000000000000040',$,'Furniture',$,$,.FURNITUREINVENTORY.,#8,(#7),'2027-02-01',#41,$);\n"
        + "#41=IFCCOSTVALUE('Now',$,IFCMONETARYMEASURE(80.),$,$,$,$,$,$,$);\n"
        + "#42=IFCRELASSIGNSTOGROUP('3Resou0000000000000042',$,$,$,(#11),$,#40);\n"
        + "ENDSEC;\n"
        + "END-ISO-10303-21;\n";

    [Fact]
    public void ResourcesAndInventories()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(ResourcesIfc4));
        var resources = model.Resources();
        Assert.Equal(new ulong[] { 22, 21 }, resources[0].Children);
        Assert.Equal(new ulong[] { 10 }, resources[0].Objects);
        Assert.Equal(20UL, resources[1].Parent);
        Assert.Equal(("PT64H", 2.0), (resources[1].Usage!.ScheduleWork, resources[1].Usage!.ScheduleUsage));
        Assert.Null(resources[2].Usage);
        var furniture = Assert.Single(model.Inventories());
        Assert.Equal(new Value.Text("2027-02-01"), furniture.LastUpdateDate);
        Assert.Equal(new ulong[] { 11 }, furniture.Items);
    }

    /// <summary>test/fixtures/synthetic-structural/structural_ifc4.ifc (#491).</summary>
    private const string StructuralIfc4 =
        "ISO-10303-21;\n"
        + "HEADER;\n"
        + "FILE_DESCRIPTION(('openbimrs/ifc #491: synthetic structural analysis fixture, AGPL-3.0-or-later'),'2;1');\n"
        + "FILE_NAME('structural_ifc4.ifc','1970-01-01T00:00:00',(''),(''),'hand-authored','hand-authored','');\n"
        + "FILE_SCHEMA(('IFC4'));\n"
        + "ENDSEC;\n"
        + "DATA;\n"
        + "#1=IFCPROJECT('3Struc0000000000000001',$,'Structure',$,$,$,$,(#3),#2);\n"
        + "#2=IFCUNITASSIGNMENT((#4,#7));\n"
        + "#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#5,$);\n"
        + "#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n"
        + "#5=IFCAXIS2PLACEMENT3D(#6,$,$);\n"
        + "#6=IFCCARTESIANPOINT((0.,0.,0.));\n"
        + "#7=IFCSIUNIT(*,.FORCEUNIT.,$,.NEWTON.);\n"
        + "#8=IFCDIRECTION((0.,0.,1.));\n"
        + "#9=IFCLOCALPLACEMENT($,#5);\n"
        + "#10=IFCSTRUCTURALANALYSISMODEL('3Struc0000000000000010',$,'Beam',$,$,.LOADING_3D.,$,(#40),(#50),#9);\n"
        + "#11=IFCRELASSIGNSTOGROUP('3Struc0000000000000011',$,$,$,(#20,#21,#22,#23),$,#10);\n"
        + "#20=IFCSTRUCTURALCURVEMEMBER('3Struc0000000000000020',$,'B1',$,$,$,#70,.RIGID_JOINED_MEMBER.,#8);\n"
        + "#21=IFCSTRUCTURALPOINTCONNECTION('3Struc0000000000000021',$,'Pinned',$,$,$,#74,#24,$);\n"
        + "#22=IFCSTRUCTURALPOINTCONNECTION('3Struc0000000000000022',$,'Spring',$,$,$,#74,#25,$);\n"
        + "#23=IFCSTRUCTURALSURFACEMEMBER('3Struc0000000000000023',$,'S1',$,$,$,#75,.SHELL.,0.2);\n"
        + "#24=IFCBOUNDARYNODECONDITION('Pin',IFCBOOLEAN(.T.),IFCBOOLEAN(.T.),IFCBOOLEAN(.T.),IFCBOOLEAN(.F.),$,$);\n"
        + "#25=IFCBOUNDARYNODECONDITION($,$,$,IFCLINEARSTIFFNESSMEASURE(5000000.),$,$,$);\n"
        + "#26=IFCRELCONNECTSSTRUCTURALMEMBER('3Struc0000000000000026',$,$,$,#20,#21,$,$,$,$);\n"
        + "#27=IFCRELCONNECTSSTRUCTURALMEMBER('3Struc0000000000000027',$,$,$,#20,#22,#24,$,0.3,$);\n"
        + "#30=IFCSTRUCTURALLOADLINEARFORCE('Snow',$,$,-1500.,$,$,$);\n"
        + "#31=IFCSTRUCTURALLOADSINGLEFORCE('Crane',$,$,-10000.,$,250.,$);\n"
        + "#32=IFCSTRUCTURALLOADCONFIGURATION('Two wheels',(#31,#31),((1.),(3.5)));\n"
        + "#33=IFCSTRUCTURALLOADSINGLEFORCE($,$,$,4500.,$,$,$);\n"
        + "#40=IFCSTRUCTURALLOADCASE('3Struc0000000000000040',$,'Snow',$,$,.LOAD_CASE.,.VARIABLE_Q.,.SNOW_S.,1.5,'Design',$);\n"
        + "#41=IFCRELASSIGNSTOGROUP('3Struc0000000000000041',$,$,$,(#43,#44),$,#40);\n"
        + "#43=IFCSTRUCTURALLINEARACTION('3Struc0000000000000043',$,'Snow on B1',$,$,#9,$,#30,.GLOBAL_COORDS.,.F.,.TRUE_LENGTH.,.CONST.);\n"
        + "#44=IFCSTRUCTURALCURVEACTION('3Struc0000000000000044',$,'Crane on B1',$,$,#9,$,#32,.LOCAL_COORDS.,$,$,.DISCRETE.);\n"
        + "#45=IFCRELCONNECTSSTRUCTURALACTIVITY('3Struc0000000000000045',$,$,$,#20,#43);\n"
        + "#46=IFCRELCONNECTSSTRUCTURALACTIVITY('3Struc0000000000000046',$,$,$,#20,#44);\n"
        + "#50=IFCSTRUCTURALRESULTGROUP('3Struc0000000000000050',$,'Results',$,$,.FIRST_ORDER_THEORY.,#40,.T.);\n"
        + "#51=IFCSTRUCTURALPOINTREACTION('3Struc0000000000000051',$,'A',$,$,#9,$,#33,.GLOBAL_COORDS.);\n"
        + "#52=IFCRELASSIGNSTOGROUP('3Struc0000000000000052',$,$,$,(#51),$,#50);\n"
        + "#53=IFCRELCONNECTSSTRUCTURALACTIVITY('3Struc0000000000000053',$,$,$,#21,#51);\n"
        + "#70=IFCPRODUCTDEFINITIONSHAPE($,$,(#71));\n"
        + "#71=IFCTOPOLOGYREPRESENTATION(#3,'Reference','Edge',(#72));\n"
        + "#72=IFCEDGE(#73,#76);\n"
        + "#73=IFCVERTEXPOINT(#6);\n"
        + "#74=IFCPRODUCTDEFINITIONSHAPE($,$,(#77));\n"
        + "#75=IFCPRODUCTDEFINITIONSHAPE($,$,(#78));\n"
        + "#76=IFCVERTEXPOINT(#79);\n"
        + "#77=IFCTOPOLOGYREPRESENTATION(#3,'Reference','Vertex',(#73));\n"
        + "#78=IFCTOPOLOGYREPRESENTATION(#3,'Reference','Face',(#80));\n"
        + "#79=IFCCARTESIANPOINT((5.,0.,0.));\n"
        + "#80=IFCFACE((#81));\n"
        + "#81=IFCFACEOUTERBOUND(#82,.T.);\n"
        + "#82=IFCPOLYLOOP((#6,#79,#83));\n"
        + "#83=IFCCARTESIANPOINT((5.,3.,0.));\n"
        + "ENDSEC;\n"
        + "END-ISO-10303-21;\n";

    [Fact]
    public void StructuralAnalysisIsOneRecord()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(StructuralIfc4));
        var found = model.StructuralAnalysis();
        Assert.Equal(new ulong[] { 20, 21, 22, 23 }, Assert.Single(found.Models).Items);
        var pin = found.Connections[0].AppliedCondition!;
        Assert.Equal(new Value.Bool(true), pin.TranslationalZ);
        Assert.IsType<Value.Null>(pin.RotationalY);
        var snow = found.Activities[0];
        Assert.Equal((20UL, false), (snow.Target!.Value, snow.IsReaction));
        var component = Assert.Single(found.Loads.Single(load => load.Id == snow.Load).Components);
        Assert.Equal(("LinearForceZ", -1500.0), (component.Name, component.Value));
        var wheels = found.Loads.Single(load => load.Id == 32);
        Assert.Equal(new[] { 1.0, 3.5 }, wheels.Locations.Select(at => at.Coordinates[0]));
    }

    /// <summary>test/fixtures/synthetic-styles/styles_ifc4.ifc (#491).</summary>
    private const string StylesIfc4 =
        "ISO-10303-21;\n"
        + "HEADER;\n"
        + "FILE_DESCRIPTION(('openbimrs/ifc #491: synthetic styles and layers fixture, AGPL-3.0-or-later'),'2;1');\n"
        + "FILE_NAME('styles_ifc4.ifc','1970-01-01T00:00:00',(''),(''),'hand-authored','hand-authored','');\n"
        + "FILE_SCHEMA(('IFC4'));\n"
        + "ENDSEC;\n"
        + "DATA;\n"
        + "#1=IFCPROJECT('3Style0000000000000001',$,'Styles',$,$,$,$,(#3),#2);\n"
        + "#2=IFCUNITASSIGNMENT((#4));\n"
        + "#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#5,$);\n"
        + "#4=IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.);\n"
        + "#5=IFCAXIS2PLACEMENT3D(#6,$,$);\n"
        + "#6=IFCCARTESIANPOINT((0.,0.,0.));\n"
        + "#7=IFCLOCALPLACEMENT($,#5);\n"
        + "#8=IFCDIRECTION((0.,0.,1.));\n"
        + "#10=IFCWALL('3Style0000000000000010',$,'W',$,$,#7,#11,$,$);\n"
        + "#11=IFCPRODUCTDEFINITIONSHAPE($,$,(#12));\n"
        + "#12=IFCSHAPEREPRESENTATION(#3,'Body','SweptSolid',(#13));\n"
        + "#13=IFCEXTRUDEDAREASOLID(#14,#5,#8,3.);\n"
        + "#14=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,4.,0.3);\n"
        + "#20=IFCSTYLEDITEM(#13,(#21,#30),'Painted');\n"
        + "#21=IFCPRESENTATIONSTYLEASSIGNMENT((#22));\n"
        + "#22=IFCSURFACESTYLE('Glass',.BOTH.,(#23));\n"
        + "#23=IFCSURFACESTYLERENDERING(#24,0.6,IFCNORMALISEDRATIOMEASURE(0.8),$,$,$,#25,IFCSPECULAREXPONENT(64.),.PHONG.);\n"
        + "#24=IFCCOLOURRGB('Sky',0.5,0.75,1.);\n"
        + "#25=IFCCOLOURRGB($,1.,1.,1.);\n"
        + "#26=IFCSURFACESTYLE('Render',.POSITIVE.,(#27));\n"
        + "#27=IFCSURFACESTYLESHADING(#24,$);\n"
        + "#30=IFCCURVESTYLE('Outline',$,IFCPOSITIVELENGTHMEASURE(0.0005),#31,.F.);\n"
        + "#31=IFCDRAUGHTINGPREDEFINEDCOLOUR('red');\n"
        + "#32=IFCFILLAREASTYLE('Hatched',(#33,#34),$);\n"
        + "#33=IFCFILLAREASTYLEHATCHING(#30,IFCPOSITIVELENGTHMEASURE(0.01),$,$,45.);\n"
        + "#34=IFCDRAUGHTINGPREDEFINEDCOLOUR('by layer');\n"
        + "#35=IFCTEXTSTYLE('Notes',$,$,#36,$);\n"
        + "#36=IFCTEXTSTYLEFONTMODEL('Notes',('Arial','sans-serif'),'italic',$,'700',IFCPOSITIVELENGTHMEASURE(0.0035));\n"
        + "#40=IFCPRESENTATIONLAYERASSIGNMENT('A-WALL','Walls',(#12),'L1');\n"
        + "#41=IFCPRESENTATIONLAYERWITHSTYLE('A-GLAZ',$,(#13),$,.T.,.F.,.F.,(#26));\n"
        + "ENDSEC;\n"
        + "END-ISO-10303-21;\n";

    [Fact]
    public void StylesAndLayers()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(StylesIfc4));
        var styles = model.Styles();
        Assert.Equal(new ulong[] { 22, 30 }, styles.StyledItems[0].Styles);
        var glass = styles.SurfaceStyles[0];
        Assert.Equal(new[] { 0.5, 0.75, 1.0 }, glass.Colour!.Rgb);
        Assert.Equal((0.6, 0.8), (glass.Transparency, glass.Rendering!.Diffuse!.Factor));
        Assert.Null(glass.Rendering.Reflection);
        Assert.Equal("red", styles.CurveStyles[0].Colour!.Name);
        Assert.Equal(new[] { "Arial", "sans-serif" }, styles.TextStyles[0].FontFamily);
        Assert.Equal(new bool?[] { null, true }, styles.Layers.Select(layer => layer.IsOn));
    }

    /// <summary>test/fixtures/synthetic-alignments/alignments_ifc4x3.ifc (#491).</summary>
    internal const string AlignmentsIfc4x3 =
        "ISO-10303-21;\n"
        + "HEADER;\n"
        + "FILE_DESCRIPTION(('openbimrs/ifc #491: synthetic alignments fixture, AGPL-3.0-or-later'),'2;1');\n"
        + "FILE_NAME('alignments_ifc4x3.ifc','1970-01-01T00:00:00',(''),(''),'hand-authored','hand-authored','');\n"
        + "FILE_SCHEMA(('IFC4X3_ADD2'));\n"
        + "ENDSEC;\n"
        + "DATA;\n"
        + "#1=IFCPROJECT('3Align0000000000000001',$,'Alignments',$,$,$,$,(#3),#2);\n"
        + "#2=IFCUNITASSIGNMENT((#4,#7));\n"
        + "#3=IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#5,$);\n"
        + "#4=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n"
        + "#5=IFCAXIS2PLACEMENT3D(#6,$,$);\n"
        + "#6=IFCCARTESIANPOINT((0.,0.,0.));\n"
        + "#7=IFCCONVERSIONBASEDUNIT(#8,.PLANEANGLEUNIT.,'DEGREE',#9);\n"
        + "#8=IFCDIMENSIONALEXPONENTS(0,0,0,0,0,0,0);\n"
        + "#9=IFCMEASUREWITHUNIT(IFCPLANEANGLEMEASURE(0.017453292519943295),#10);\n"
        + "#10=IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.);\n"
        + "#11=IFCLOCALPLACEMENT($,#5);\n"
        + "#20=IFCALIGNMENT('3Align0000000000000020',$,'Railway',$,$,#11,$,$);\n"
        + "#21=IFCALIGNMENT('3Align0000000000000021',$,'Track 2',$,$,#11,$,$);\n"
        + "#22=IFCRELAGGREGATES('3Align0000000000000022',$,$,$,#1,(#20));\n"
        + "#23=IFCRELAGGREGATES('3Align0000000000000023',$,$,$,#20,(#21));\n"
        + "#24=IFCRELNESTS('3Align0000000000000024',$,$,$,#20,(#30,#50,#70));\n"
        + "#25=IFCRELNESTS('3Align0000000000000025',$,$,$,#21,(#60));\n"
        + "#26=IFCRELNESTS('3Align0000000000000026',$,$,$,#20,(#80,#81));\n"
        + "#30=IFCALIGNMENTHORIZONTAL('3Align0000000000000030',$,$,$,$,#11,$);\n"
        + "#31=IFCRELNESTS('3Align0000000000000031',$,$,$,#30,(#32,#33,#34));\n"
        + "#32=IFCALIGNMENTSEGMENT('3Align0000000000000032',$,$,$,$,#11,$,#35);\n"
        + "#33=IFCALIGNMENTSEGMENT('3Align0000000000000033',$,$,$,$,#11,$,#36);\n"
        + "#34=IFCALIGNMENTSEGMENT('3Align0000000000000034',$,$,$,$,#11,$,#37);\n"
        + "#35=IFCALIGNMENTHORIZONTALSEGMENT($,$,#38,90.,0.,0.,100000.,$,.LINE.);\n"
        + "#36=IFCALIGNMENTHORIZONTALSEGMENT($,$,#39,90.,0.,-500000.,60000.,$,.CLOTHOID.);\n"
        + "#37=IFCALIGNMENTHORIZONTALSEGMENT($,$,#40,86.56225323,-500000.,-500000.,0.,$,.CIRCULARARC.);\n"
        + "#38=IFCCARTESIANPOINT((0.,0.));\n"
        + "#39=IFCCARTESIANPOINT((0.,100000.));\n"
        + "#40=IFCCARTESIANPOINT((1199.7,159978.4));\n"
        + "#50=IFCALIGNMENTVERTICAL('3Align0000000000000050',$,$,$,$,#11,$);\n"
        + "#51=IFCRELNESTS('3Align0000000000000051',$,$,$,#50,(#52,#53));\n"
        + "#52=IFCALIGNMENTSEGMENT('3Align0000000000000052',$,$,$,$,#11,$,#54);\n"
        + "#53=IFCALIGNMENTSEGMENT('3Align0000000000000053',$,$,$,$,#11,$,#55);\n"
        + "#54=IFCALIGNMENTVERTICALSEGMENT($,$,0.,160000.,12000.,0.02,0.02,$,.CONSTANTGRADIENT.);\n"
        + "#55=IFCALIGNMENTVERTICALSEGMENT($,$,160000.,0.,15200.,0.02,0.02,$,.CONSTANTGRADIENT.);\n"
        + "#60=IFCALIGNMENTVERTICAL('3Align0000000000000060',$,$,$,$,#11,$);\n"
        + "#61=IFCRELNESTS('3Align0000000000000061',$,$,$,#60,(#62,#63));\n"
        + "#62=IFCALIGNMENTSEGMENT('3Align0000000000000062',$,$,$,$,#11,$,#64);\n"
        + "#63=IFCALIGNMENTSEGMENT('3Align0000000000000063',$,$,$,$,#11,$,#65);\n"
        + "#64=IFCALIGNMENTVERTICALSEGMENT($,$,0.,160000.,12500.,0.,0.,$,.CONSTANTGRADIENT.);\n"
        + "#65=IFCALIGNMENTVERTICALSEGMENT($,$,160000.,0.,12500.,0.,0.,$,.CONSTANTGRADIENT.);\n"
        + "#70=IFCALIGNMENTCANT('3Align0000000000000070',$,$,$,$,#11,$,1500.);\n"
        + "#71=IFCRELNESTS('3Align0000000000000071',$,$,$,#70,(#72,#73,#74));\n"
        + "#72=IFCALIGNMENTSEGMENT('3Align0000000000000072',$,$,$,$,#11,$,#75);\n"
        + "#73=IFCALIGNMENTSEGMENT('3Align0000000000000073',$,$,$,$,#11,$,#76);\n"
        + "#74=IFCALIGNMENTSEGMENT('3Align0000000000000074',$,$,$,$,#11,$,#77);\n"
        + "#75=IFCALIGNMENTCANTSEGMENT($,$,0.,100000.,0.,$,0.,$,.CONSTANTCANT.);\n"
        + "#76=IFCALIGNMENTCANTSEGMENT($,$,100000.,60000.,0.,120.,0.,0.,.LINEARTRANSITION.);\n"
        + "#77=IFCALIGNMENTCANTSEGMENT($,$,160000.,0.,120.,$,0.,$,.CONSTANTCANT.);\n"
        + "#80=IFCREFERENT('3Align0000000000000080',$,'Start',$,$,#82,$,.STATION.);\n"
        + "#81=IFCREFERENT('3Align0000000000000081',$,'Equation',$,$,#83,$,.STATION.);\n"
        + "#82=IFCLINEARPLACEMENT($,#84,$);\n"
        + "#83=IFCLINEARPLACEMENT($,#85,$);\n"
        + "#84=IFCAXIS2PLACEMENTLINEAR(#86,$,$);\n"
        + "#85=IFCAXIS2PLACEMENTLINEAR(#87,$,$);\n"
        + "#86=IFCPOINTBYDISTANCEEXPRESSION(IFCLENGTHMEASURE(0.),$,$,$,#88);\n"
        + "#87=IFCPOINTBYDISTANCEEXPRESSION(IFCLENGTHMEASURE(50000.),$,$,$,#88);\n"
        + "#88=IFCPOLYLINE((#6,#89));\n"
        + "#89=IFCCARTESIANPOINT((0.,160000.,0.));\n"
        + "#90=IFCPROPERTYSET('3Align0000000000000090',$,'Pset_Stationing',$,(#92));\n"
        + "#91=IFCPROPERTYSET('3Align0000000000000091',$,'Pset_Stationing',$,(#93,#94));\n"
        + "#92=IFCPROPERTYSINGLEVALUE('Station',$,IFCLENGTHMEASURE(1000000.),$);\n"
        + "#93=IFCPROPERTYSINGLEVALUE('IncomingStation',$,IFCLENGTHMEASURE(1050000.),$);\n"
        + "#94=IFCPROPERTYSINGLEVALUE('Station',$,IFCLENGTHMEASURE(2000000.),$);\n"
        + "#95=IFCRELDEFINESBYPROPERTIES('3Align0000000000000095',$,$,$,(#80),#90);\n"
        + "#96=IFCRELDEFINESBYPROPERTIES('3Align0000000000000096',$,$,$,(#81),#91);\n"
        + "#97=IFCRELPOSITIONS('3Align0000000000000097',$,$,$,#20,(#80,#81));\n"
        + "ENDSEC;\n"
        + "END-ISO-10303-21;\n";

    [Fact]
    public void AlignmentsAreInMetresAndRadians()
    {
        using var model = IfcModel.Parse(Fixtures.Bytes(AlignmentsIfc4x3));
        var alignments = model.Alignments();
        var railway = alignments[0];
        Assert.Equal("LINE", railway.Horizontal[0].PredefinedType);
        Assert.Equal(System.Math.PI / 2, railway.Horizontal[0].StartDirection, 12);
        Assert.Equal(1.5, railway.RailHeadDistance!.Value, 12);
        Assert.Null(railway.Stations[0].IncomingStation);
        Assert.Equal((20UL, 30UL), (alignments[1].Parent!.Value, alignments[1].HorizontalLayout!.Value));
        Assert.Empty(alignments[1].Horizontal);
    }
}
