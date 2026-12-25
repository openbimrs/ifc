// P/Invoke declarations for the openbim-ifc C ABI v0.1 (openbim_ifc.h).
//
// One declaration per export, named exactly as in the header, with blittable
// parameters only: pointers, integers and the two structs below. Nothing is
// marshalled, so every call is a plain native call. The crate's
// `tests/conformance.rs` holds this file to the header: every function and
// status code declared, each with the header's parameter count.

using System.Runtime.InteropServices;

namespace OpenBim.Ifc.Native;

/// <summary>One node of a value tape (<c>OpenbimIfcValueNode</c>).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct ValueNode
{
    public int Kind;
    public uint ChildCount;
    public long IntValue;
    public double RealValue;
    public ulong StrOffset;
    public ulong StrLen;
}

/// <summary>Counts from one validation run (<c>OpenbimIfcValidationSummary</c>).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct NativeValidationSummary
{
    public nuint FindingCount;
    public nuint Errors;
    public nuint EvaluationErrors;
    public nuint Warnings;
    public nuint Unsupported;
    public uint Conformant;
    public uint Truncated;
}

/// <summary>How much history a model holds (<c>OpenbimIfcHistoryState</c>).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct NativeHistoryState
{
    public nuint Limit;
    public nuint Undo;
    public nuint Redo;
}

/// <summary>Counts from one validation run with EXPRESS rules (<c>OpenbimIfcExpressValidationSummary</c>).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct NativeExpressValidationSummary
{
    public nuint FindingCount;
    public nuint Errors;
    public nuint EvaluationErrors;
    public nuint Warnings;
    public nuint Indeterminate;
    public nuint Unsupported;
    public uint Conformant;
    public uint Truncated;
}

/// <summary>ABI and crate versions (<c>OpenbimIfcVersion</c>).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct NativeVersion
{
    public ushort AbiMajor;
    public ushort AbiMinor;
    public ushort AbiPatch;
    public ushort CrateMajor;
    public ushort CrateMinor;
    public ushort CratePatch;
}

/// <summary>The <c>OPENBIM_IFC_KIND_*</c> codes of a tape node.</summary>
internal static class Kind
{
    public const int Null = 0;
    public const int Derived = 1;
    public const int Bool = 2;
    public const int Unknown = 3;
    public const int Integer = 4;
    public const int Real = 5;
    public const int Text = 6;
    public const int Binary = 7;
    public const int Enum = 8;
    public const int Ref = 9;
    public const int List = 10;
    public const int Typed = 11;
    public const int Exact = 12;
}

/// <summary>The <c>OPENBIM_IFC_PARSE_*</c> flag bits.</summary>
internal static class ParseFlags
{
    public const uint SkipMalformed = 1;
    public const uint CheckReferences = 2;
    public const uint AcceptRealWithoutPoint = 4;
}

internal static unsafe partial class NativeMethods
{
    /// <summary>The C ABI's shared library: <c>openbim_ifc_capi.dll</c>,
    /// <c>libopenbim_ifc_capi.so</c> or <c>libopenbim_ifc_capi.dylib</c>.</summary>
    internal const string Library = "openbim_ifc_capi";

    static NativeMethods() => NativeLibraryLoader.Register();

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_add(ulong model, byte* type_name, nuint type_len, nuint attribute_count, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len, ulong* out_id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_attribute(ulong model, ulong id, nuint index, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_attribute_by_name(ulong model, ulong id, byte* name, nuint name_len, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_attribute_names(ulong model, ulong id, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_attributes(ulong model, ulong id, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_get_value(ulong model, ulong id, byte* path, nuint path_len, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_fillings(ulong model, ulong id, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_inverse_attribute_names(ulong model, ulong id, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_inverse_references(ulong model, ulong id, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_occurrences(ulong model, ulong id, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_openings(ulong model, ulong id, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_remove(ulong model, ulong id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_remove_with_relationships(ulong model, ulong id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_set_attribute(ulong model, ulong id, nuint index, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_set_attribute_by_name(ulong model, ulong id, byte* name, nuint name_len, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_set_attribute_by_name_plain(ulong model, ulong id, byte* name, nuint name_len, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_set_value(ulong model, ulong id, byte* path, nuint path_len, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_total_inverses(ulong model, ulong id, nuint* out_count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_type(ulong model, ulong id, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_type_object(ulong model, ulong id, ulong* out_id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_voided_element(ulong model, ulong id, ulong* out_id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_graphs_destroy(ulong graphs);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_curves_destroy(ulong curves);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_curves_positions(ulong curves, nuint index, float* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_curves_records(ulong curves, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_graphs_payload(ulong graphs, nuint index, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_graphs_records(ulong graphs, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_layers_destroy(ulong layers);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_layers_indices(ulong layers, nuint index, uint* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_layers_positions(ulong layers, nuint index, float* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_layers_records(ulong layers, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_last_error_code(ulong model, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_last_error_message(ulong model, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_last_error_span(ulong model, nuint* out_start, nuint* out_end);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_live_models(nuint* out_count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_meshes_destroy(ulong meshes);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_meshes_indices(ulong meshes, nuint index, uint* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_meshes_positions(ulong meshes, nuint index, float* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_meshes_records(ulong meshes, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_by_guid(ulong model, byte* global_id, nuint global_len, ulong* out_id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_classifications(ulong model, ulong @object, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_cost(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_convert_length_unit(ulong model, byte* target, nuint target_len, uint flags, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_convert_unit_value(ulong model, double value, ulong from, ulong to, double* out_value);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_convert_unit(double value, byte* from, nuint from_len, byte* to, nuint to_len, double* out_value);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_format_length(double value, byte* unit, nuint unit_len, uint style, uint places, byte* display_unit, nuint display_unit_len, uint flags, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_create(ulong* out_model);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_dangling_references(ulong model, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_destroy(ulong model);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_diagnostic(ulong model, nuint index, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_diagnostic_count(ulong model, nuint* out_count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_duplicate_global_ids(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_georeferencing(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_header(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_ids(ulong model, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_ids_of_type(ulong model, byte* type_name, nuint type_len, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_ids_of_type_including_subtypes(ulong model, byte* type_name, nuint type_len, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_len(ulong model, nuint* out_count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_material(ulong model, ulong @object, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_open(byte* path, nuint path_len, ulong* out_model, byte* error_buffer, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_open_mapped(byte* path, nuint path_len, ulong* out_model, byte* error_buffer, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_open_mapped_with_options(byte* path, nuint path_len, uint flags, ulong* out_model, byte* error_buffer, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_open_with_options(byte* path, nuint path_len, uint flags, ulong* out_model, byte* error_buffer, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_parse(byte* data, nuint len, ulong* out_model, byte* error_buffer, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_parse_ifcxml(byte* data, nuint len, byte* profile, nuint profile_len, ulong* out_model, byte* error_buffer, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_parse_with_options(byte* data, nuint len, uint flags, ulong* out_model, byte* error_buffer, nuint capacity);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_critical_path(ulong model, byte* start, nuint start_len, ulong schedule, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_offset_working_days(ulong model, ulong calendar, byte* date, nuint date_len, long days, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_schedule(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_working_days(ulong model, ulong calendar, byte* from, nuint from_len, byte* to, nuint to_len, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_apply_patch(ulong model, byte* patch, nuint len);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_patch_from(ulong model, ulong @base, uint flags, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_approvals(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_constraints(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_controls(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_resources(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_inventories(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_structural_analysis(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_styles(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_alignments(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_entity_referenced_entities(ulong model, ulong id, nuint max_depth, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_entity_info(ulong model, byte* type_name, nuint type_len, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_type_info(ulong model, byte* type_name, nuint type_len, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_curves(ulong model, ulong* ids, nuint id_count, byte* representation, nuint representation_len, ulong* out_curves);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_geometry(ulong model, ulong* ids, nuint id_count, uint encoding, ulong* out_graphs);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_layer_meshes(ulong model, ulong* ids, nuint id_count, uint flags, ulong* out_layers);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_measures(ulong model, ulong* ids, nuint id_count, uint flags, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_sections(ulong model, double* plane, ulong* ids, nuint id_count, uint flags, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_meshes(ulong model, ulong* ids, nuint id_count, ulong* out_meshes);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_meshes_in(ulong model, ulong* ids, nuint id_count, byte* representation, nuint representation_len, byte* contexts, nuint* context_lens, nuint context_count, ulong* out_meshes);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_meshes_for(ulong model, ulong* ids, nuint id_count, byte* representation, nuint representation_len, ulong* out_meshes);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_product_placements(ulong model, ulong* ids, nuint id_count, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_property_sets(ulong model, ulong @object, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_property_sets_many(ulong model, ulong* ids, nuint id_count, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_export_table(ulong model, byte* query, nuint query_len, byte** columns, nuint* column_lengths, nuint column_count, uint format, uint key, byte* @null, nuint null_len, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_import_table(ulong model, byte* data, nuint data_len, uint format, uint key, byte* @null, nuint null_len, uint flags, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_run_tool(ulong model, byte* name, nuint name_len, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len, byte* data, nuint data_len, ulong other, ulong* out_outcome);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_tool_outcome_report(ulong outcome, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_tool_outcome_file(ulong outcome, nuint index, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_tool_outcome_destroy(ulong outcome);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_purge(ulong model, byte** classes, nuint* class_lengths, nuint class_count, uint flags, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_remove_product(ulong model, ulong product, uint flags, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_remove_property(ulong model, ulong @object, byte* set, nuint set_len, byte* name, nuint name_len);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_copy_product(ulong model, ulong product, ulong placement, double* offset, uint flags, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_append(ulong target, ulong source, ulong* ids, nuint id_count, uint global_ids, uint flags, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_remove_representation(ulong model, ulong representation, uint flags, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_resolve_unit(ulong model, byte* measure_type, nuint measure_len, ulong unit, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_schema(ulong model, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_select(ulong model, byte* query, nuint query_len, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_select_from(ulong model, byte* query, nuint query_len, ulong* @base, nuint base_count, ulong* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_set_header(ulong model, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_author(ulong model, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len, ulong* out_ids, nuint ids_capacity, nuint* out_count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_create_entity(ulong model, byte* type_name, nuint type_len, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len, ulong* out_id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_set_properties(ulong model, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len, ulong* out_properties, nuint properties_capacity, nuint* out_count);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_set_property(ulong model, ulong @object, byte* set, nuint set_len, byte* name, nuint name_len, ValueNode* nodes, nuint node_count, byte* strings, nuint string_len, byte* set_type, nuint set_type_len, ulong* out_id);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_spatial_tree(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_systems(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_unreachable_products(ulong model, nuint* out_count, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_set_history_limit(ulong model, nuint limit);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_history(ulong model, NativeHistoryState* out_state);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_clear_history(ulong model);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_undo(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_redo(ulong model, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_validate(ulong model, nuint max_findings, NativeValidationSummary* out_summary, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_validate_express(ulong model, byte* express, nuint express_len, nuint max_findings, NativeExpressValidationSummary* out_summary, ValueNode* nodes, nuint node_capacity, nuint* out_nodes_required, byte* strings, nuint string_capacity, nuint* out_strings_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_write(ulong model, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_write_ifcxml(ulong model, byte* profile, nuint profile_len, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_model_write_ifczip(ulong model, byte* inner, nuint inner_len, byte* profile, nuint profile_len, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_name_based_guid(byte** parts, nuint* part_lengths, nuint part_count, byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_new_guid(byte* buffer, nuint capacity, nuint* out_required);

    [DllImport(Library, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
    internal static extern IfcStatus openbim_ifc_v0_1_version(NativeVersion* out_version);
}
