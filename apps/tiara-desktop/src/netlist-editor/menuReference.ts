// TIARA menu definition. Handler names and addresses are optional navigation metadata.
export interface NetlistMenuReference
{
  readonly id: string; readonly caption: string; readonly label: string;
  readonly accelerator?: number; readonly shortcut?: string; readonly separator?: boolean;
  readonly handler?: string; readonly address?: string; readonly children?: readonly NetlistMenuReference[];
}
export const netlistMenuReference: readonly NetlistMenuReference[] = [
  { "id": "MFile", "caption": "&File", "label": "File", "accelerator": 0, "children": [
    { "id": "MINew", "caption": "&New", "label": "New", "accelerator": 0, "shortcut": "Ctrl+N", "handler": "MINewClick", "address": "01531db0" },
    { "id": "MIOpen", "caption": "&Open...", "label": "Open...", "accelerator": 0, "shortcut": "Ctrl+O", "handler": "MIOpenClick", "address": "01531f80" },
    { "id": "MISave", "caption": "&Save", "label": "Save", "accelerator": 0, "shortcut": "Ctrl+S", "handler": "MISaveClick", "address": "01532020" },
    { "id": "MISaveAs", "caption": "Save &As...", "label": "Save As...", "accelerator": 5, "handler": "MISaveAsClick", "address": "015320c0" },
    { "id": "MFN1", "caption": "-", "label": "-", "separator": true },
    { "id": "MIPrint", "caption": "&Print...", "label": "Print...", "accelerator": 0, "shortcut": "Ctrl+P", "handler": "MIPrintClick", "address": "015322f0" },
    { "id": "MIPrinterSetup", "caption": "Printer &Setup...", "label": "Printer Setup...", "accelerator": 8, "handler": "MIPrinterSetupClick", "address": "01532430" },
    { "id": "MFN2", "caption": "-", "label": "-", "separator": true },
    { "id": "MIExit", "caption": "&Close Netlist Editor", "label": "Close Netlist Editor", "accelerator": 0, "handler": "MIExitClick", "address": "01532450" },
  ] },
  { "id": "MEdit", "caption": "&Edit", "label": "Edit", "accelerator": 0, "children": [
    { "id": "MIUndo", "caption": "&Undo", "label": "Undo", "accelerator": 0, "shortcut": "Ctrl+Z", "handler": "MIUndoClick", "address": "01532460" },
    { "id": "MEN1", "caption": "-", "label": "-", "separator": true },
    { "id": "MICut", "caption": "Cu&t", "label": "Cut", "accelerator": 2, "shortcut": "Ctrl+X", "handler": "MICutClick", "address": "01532480" },
    { "id": "MICopy", "caption": "&Copy", "label": "Copy", "accelerator": 0, "shortcut": "Ctrl+C", "handler": "MICopyClick", "address": "015324a0" },
    { "id": "MIPaste", "caption": "&Paste", "label": "Paste", "accelerator": 0, "shortcut": "Ctrl+V", "handler": "MIPasteClick", "address": "015324c0" },
    { "id": "MIDelete", "caption": "&Delete", "label": "Delete", "accelerator": 0, "shortcut": "Ctrl+Delete", "handler": "MIDeleteClick", "address": "01532510" },
    { "id": "MISelectAll", "caption": "&Select All", "label": "Select All", "accelerator": 0, "shortcut": "Ctrl+A", "handler": "MISelectAllClick", "address": "01532530" },
    { "id": "MEN2", "caption": "-", "label": "-", "separator": true },
    { "id": "MIFind", "caption": "&Find...", "label": "Find...", "accelerator": 0, "shortcut": "Ctrl+F", "handler": "MIFindClick", "address": "01532550" },
    { "id": "MIReplace", "caption": "&Replace...", "label": "Replace...", "accelerator": 0, "shortcut": "Ctrl+R", "handler": "MIReplaceClick", "address": "01532580" },
    { "id": "MISearchAgain", "caption": "Search &Again", "label": "Search Again", "accelerator": 7, "shortcut": "F3", "handler": "MISearchAgainClick", "address": "015325a0" },
  ] },
  { "id": "MAnalysis", "caption": "&Analysis", "label": "Analysis", "accelerator": 0, "children": [
    { "id": "MIERC", "caption": "ERC", "label": "ERC", "handler": "MIERCClick", "address": "015325c0" },
    { "id": "MICompile", "caption": "&Compile", "label": "Compile", "accelerator": 0, "handler": "MICompileClick", "address": "01532670" },
    { "id": "MIMode", "caption": "&Mode...", "label": "Mode...", "accelerator": 0, "handler": "MIModeClick", "address": "01532840" },
    { "id": "MISetParameters", "caption": "&Set Parameters...", "label": "Set Parameters...", "accelerator": 0, "handler": "MISetParametersClick", "address": "01532880" },
    { "id": "MAN1", "caption": "-", "label": "-", "separator": true },
    { "id": "MIDCAnalysis", "caption": "&DC Analysis", "label": "DC Analysis", "accelerator": 0, "children": [
      { "id": "MIDCCalculateNodalVoltages", "caption": "&Calculate nodal voltages", "label": "Calculate nodal voltages", "accelerator": 0, "handler": "MIDCCalculateNodalVoltagesClick", "address": "01533110" },
      { "id": "MIDCTransferCharacteristic", "caption": "&DC Transfer Characteristic...", "label": "DC Transfer Characteristic...", "accelerator": 0, "handler": "MIDCTransferCharacteristicClick", "address": "015331b0" },
      { "id": "MITemperatureAnalysis", "caption": "&Temperature Analysis...", "label": "Temperature Analysis...", "accelerator": 0, "handler": "MITemperatureAnalysisClick", "address": "01533230" },
    ] },
    { "id": "MIACAnalysis", "caption": "&AC Analysis", "label": "AC Analysis", "accelerator": 0, "children": [
      { "id": "MIACCalculateNodalVoltages", "caption": "&Calculate nodal voltages", "label": "Calculate nodal voltages", "accelerator": 0, "handler": "MIACCalculateNodalVoltagesClick", "address": "01533280" },
      { "id": "MIACTransferCharacteristic", "caption": "&AC Transfer Characteristic...", "label": "AC Transfer Characteristic...", "accelerator": 0, "handler": "MIACTransferCharacteristicClick", "address": "01533320" },
      { "id": "MIACMultisineAnalysis", "caption": "AC Multisine Analysis...", "label": "AC Multisine Analysis...", "handler": "MIACMultisineAnalysisClick", "address": "015333d0" },
      { "id": "MIACVectorDiagram", "caption": "&Phasor Diagram", "label": "Phasor Diagram", "accelerator": 0, "handler": "MIACVectorDiagramClick", "address": "015334f0" },
      { "id": "MIACTimeFunction", "caption": "&Time Function...", "label": "Time Function...", "accelerator": 0, "handler": "MIACTimeFunctionClick", "address": "01533530" },
    ] },
    { "id": "MITransient", "caption": "&Transient...", "label": "Transient...", "accelerator": 0, "handler": "MITransientClick", "address": "01533570" },
    { "id": "MISteadyStateSolver", "caption": "St&eady State Solver...", "label": "Steady State Solver...", "accelerator": 2, "handler": "MISteadyStateSolverClick", "address": "015336b0" },
    { "id": "MIFourier", "caption": "Fourier Analysis", "label": "Fourier Analysis", "children": [
      { "id": "MIFourierSeries", "caption": "Fourier Series...", "label": "Fourier Series...", "handler": "MIFourierSeriesClick", "address": "015336e0" },
      { "id": "MIFourierSpectrum", "caption": "Fourier Spectrum...", "label": "Fourier Spectrum...", "handler": "MIFourierSpectrumClick", "address": "01533720" },
    ] },
    { "id": "MIDigitalTransient", "caption": "Digital Transient...", "label": "Digital Transient...", "handler": "MIDigitalTransientClick", "address": "015338f0" },
    { "id": "MISymbolic", "caption": "&Symbolic", "label": "Symbolic", "accelerator": 0, "children": [
      { "id": "MIDCResult", "caption": "DC Result", "label": "DC Result", "handler": "MIDCResultClick", "address": "01533930" },
      { "id": "MISemisymbolicDCResult", "caption": "Semi-symbolic DC Result", "label": "Semi-symbolic DC Result", "handler": "MISemisymbolicDCResultClick", "address": "01533960" },
      { "id": "MASN1", "caption": "-", "label": "-", "separator": true },
      { "id": "MIACResult", "caption": "AC Result", "label": "AC Result", "handler": "MIACResultClick", "address": "01533990" },
      { "id": "MISemisymbolicACResult", "caption": "Semi-symbolic AC Result", "label": "Semi-symbolic AC Result", "handler": "MISemisymbolicACResultClick", "address": "015339c0" },
      { "id": "MASN2", "caption": "-", "label": "-", "separator": true },
      { "id": "MIACTransfer", "caption": "AC transfer", "label": "AC transfer", "handler": "MIACTransferClick", "address": "015339f0" },
      { "id": "MISemisymbolicACTransfer", "caption": "Semi-symbolic AC transfer", "label": "Semi-symbolic AC transfer", "handler": "MISemisymbolicACTransferClick", "address": "01533a20" },
      { "id": "MASN3", "caption": "-", "label": "-", "separator": true },
      { "id": "MIPolesandZeros", "caption": "Poles and Zeros", "label": "Poles and Zeros", "handler": "MIPolesandZerosClick", "address": "01533a50" },
      { "id": "MISemisymbolicTransient", "caption": "Semi-symbolic transient", "label": "Semi-symbolic transient", "handler": "MISemisymbolicTransientClick", "address": "01533a80" },
    ] },
    { "id": "MINoiseAnalysis", "caption": "&Noise Analysis...", "label": "Noise Analysis...", "accelerator": 0, "handler": "MINoiseAnalysisClick", "address": "01533ae0" },
    { "id": "MAN2", "caption": "-", "label": "-", "separator": true },
    { "id": "MIOption", "caption": "&Options...", "label": "Options...", "accelerator": 0, "handler": "MIOptionClick", "address": "01533b40" },
    { "id": "MIShowWarnings", "caption": "Show &Warnings", "label": "Show Warnings", "accelerator": 5, "handler": "MIShowWarningsClick", "address": "01533ba0" },
  ] },
  { "id": "MHelp", "caption": "&Help", "label": "Help", "accelerator": 0, "children": [
    { "id": "MINetlistEditor", "caption": "&Netlist Editor", "label": "Netlist Editor", "accelerator": 0, "handler": "MINetlistEditorClick", "address": "01533c50" },
  ] },
];
