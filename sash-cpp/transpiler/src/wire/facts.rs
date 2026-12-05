use super::ast::{CollectionKind, Position, Scalar, Source};
use super::{required, NodeFact};
use serde::Deserialize;

record!(Facts {
    scopes: Vec<Scope>,
    bindings: Vec<Binding>,
    node_scopes: Vec<NodeFact<u64>>,
    references: Vec<NodeFact<BindingUse>>,
    types: Types,
    functions: Vec<Function>,
    operations: Vec<Operation>,
    collection_calls: Vec<CollectionCall>,
    binding_properties: BindingProperties,
    acquisitions: Vec<NodeFact<Acquisition>>,
    function_outputs: Vec<FunctionOutput>,
    input_observations: Vec<InputVisits>,
    loop_transfers: Vec<NodeFact<LoopTransfer>>,
    source_fds: Vec<i32>,
    external_dependencies: Vec<String>,
    native_lowering: NativeLowering,
});
record!(Scope { id: u64, owner: ScopeKind, node: Option<u64>, inputs: Option<u64> });
tagged!(ScopeKind {
    Global {},
    Function { name: String },
    Capture { parent: u64, ordinal: u64 },
    Predicate { parent: u64 },
});
record!(Binding {
    id: String,
    name: String,
    owner: u64
});
record!(BindingUse {
    reference: BindingRef,
    role: BindingRole
});
tagged!(BindingRef {
    Ordinary { binding: String },
    Arguments { owner: u64 },
    Slot { owner: u64, index: usize },
});
tagged!(BindingRole {
    Value {},
    Target {},
    Container {},
    CollectionArgument { slot: usize },
    AttestSubject {},
    PredicateBinder {},
});
record!(Types {
    bindings: Vec<BindingType>,
    scalar_words: Vec<NodeFact<Option<Scalar>>>,
    arithmetic_inputs: Vec<NodeFact<Option<Scalar>>>,
    assignment_values: Vec<NodeFact<AssignmentValue>>,
    integer_operands: Vec<NodeFact<IntegerOperand>>,
    checked_defaults: Vec<NodeFact<i64>>,
    for_bindings: Vec<NodeFact<Scalar>>,
});
record!(BindingType { binding: String, scalar_or_element: Scalar, collection: Option<CollectionKind> });
record!(CollectionType {
    kind: CollectionKind,
    element: Scalar
});
tagged!(AssignmentValue {
    Scalar { target: Option<Scalar>, integer_literal: Option<i64> },
    Collection { target: Option<CollectionType>, from_array: Option<String> },
});
tagged!(IntegerOperand {
    Literal { value: i64 },
    TypedValue {},
    LegacyReturnDisposition {},
});
record!(Function {
    name: String,
    result: ResultKind,
    exits: Exits,
    scalars: ScalarSignature,
    collections: Option<CollectionSignature>,
});
choices!(ResultKind { Void, Status, Int });
tagged!(Exits { Int {}, Status {}, Returns { callees: Vec<String> } });
record!(ScalarSignature { arity: Arity, defects: Vec<ArityDefect> });
tagged!(Arity { Fixed { min: usize, max: usize }, Variadic { floor: usize } });
tagged!(ArityDefect {
    Hole { index: usize },
    Mixed { index: usize },
    RequiredAfterOptional { index: usize },
});
record!(CollectionSignature { arity: usize, slots: [Option<CollectionType>; 5] });
record!(CollectionCall {
    caller: Option<String>,
    callee: String,
    source: Source,
    definition: Source,
    arguments: Vec<CollectionArgument>,
});
record!(CollectionArgument { name: String, source: Source, position: usize, binding: Option<SlotBinding> });
tagged!(SlotBinding {
    Collection { r#type: CollectionType },
    Forwarded { index: usize },
});
record!(Operation { source: Source, name: String, target: CommandTarget, intrinsic_verdict: Option<IntrinsicVerdict> });
tagged!(CommandTarget {
    Builtin { builtin: Builtin },
    Intrinsic { denotation: Denotation },
    Function {},
    External {},
});
choices!(Denotation {
    Int,
    String,
    Statement
});
choices!(IntrinsicVerdict {
    Presence,
    Match,
    Creation
});
choices!(Builtin {
    Write,
    NegateTestResult,
    SetTestFromStatus,
    SetTestFromPipe,
    LetExit,
    TestValue,
    StoreBgPid,
    TrapSignal,
    SignalFlag,
    SignalCheckpoint,
    TableDelete,
    TableDeleteIdx,
    Echo,
    Test,
    Noop,
    Exit,
    Fail,
    Exec,
    Cd,
    Wait,
    Close,
    Attest,
    Read,
    Mapfile,
    Argv,
    Glob,
    Rglob,
    Break,
    Continue,
    Return,
    Signal,
    Unset,
    Len,
    Strlen,
    Keys,
    Slice,
    Join,
    Sub,
    Gsub,
    Match,
    MatchAll,
    Toupper,
    Tolower,
    Basename,
    Dirname,
    Other,
});
record!(BindingProperties {
    consts: Vec<ConstBinding>,
    scratch: Vec<ScratchBinding>,
    err_imports: Option<Vec<String>>,
    immutable: Vec<String>,
    global_storage: Vec<GlobalStorage>,
});
record!(ConstBinding {
    binding: String,
    source: Source
});
record!(ScratchBinding { binding: String, node: Option<u64>, diagnostic: Position });
record!(GlobalStorage {
    binding: String,
    storage: Storage
});
choices!(Storage { Int, String, Table });
record!(Acquisition {
    source: Source,
    classification: AcquisitionKind
});
tagged!(AcquisitionKind {
    Value { introduces_taint: bool },
    Output { buffer_eligible: bool },
    FileRead {},
    Unresolved {},
});
record!(OutputPaths { direct: bool, owners: Vec<String>, stdin: bool });
record!(FunctionOutput {
    name: String,
    paths: OutputPaths
});
record!(InputVisits { node: u64, observations: Vec<InputObservation> });
record!(InputObservation {
    source: Source,
    observation: InputKind
});
tagged!(InputKind {
    Output { site: OutputSite, paths: OutputPaths, stdin: Vec<TaintOrigin>, origins: Vec<TaintOrigin> },
    Reader { input: ReaderInput, target: String, origins: Vec<TaintOrigin> },
});
choices!(OutputSite {
    Capture,
    PipelineStage
});
choices!(ReaderInput {
    Arguments,
    Stdin,
    Pipeline
});
tagged!(TaintOrigin {
    Shared { owner: String },
    AbandonedShared { owner: String },
    Unrefreshed {},
    Incoming {},
    Stdin {},
});
record!(LoopTransfer {
    source: Source,
    target: Source,
    kind: TransferKind
});
choices!(TransferKind { Break, Continue });

record!(NativeLowering {
    origins: Vec<LoweringOrigin>,
    private_initializations: Vec<PrivateInitialization>,
    scratch_constructions: Vec<ScratchConstruction>,
    capture_results: Vec<NodeFact<CaptureResult>>,
    stage_redirects: Vec<NodeFact<StageRedirects>>,
    exec_targets: Vec<NodeFact<ExecTarget>>,
    handler_inputs: Vec<HandlerInputs>,
    observations: Vec<Observation>,
    exiting_signals: Vec<i32>,
});
record!(LoweringOrigin {
    id: u64,
    source: Option<Source>,
    diagnostic: Position,
    parent: Option<u64>,
    attest: Option<Position>,
    for_binding: bool,
    nonempty_test: bool,
    body: Option<BodyOrigin>,
    result_context: Option<ResultContext>,
});
record!(BodyOrigin {
    kind: BodyKind,
    source: Source
});
choices!(BodyKind { Function, Capture });
choices!(ResultContext {
    Statement,
    Condition,
    LogicalGuard,
    Negation,
    Return
});
record!(VarRef {
    name: String,
    version: u64,
    r#type: Scalar
});
record!(PrivateInitialization {
    target: VarRef,
    body_origin: u64
});
record!(ScratchConstruction { origin: u64, bindings: Vec<String> });
record!(CaptureResult {
    source: Source,
    result: CaptureKind
});
tagged!(CaptureKind { Value { r#type: Scalar }, Stdout {} });
record!(StageRedirects {
    source: Source,
    timing: StageRedirectTiming,
    parent_targets: Vec<bool>,
});
choices!(StageRedirectTiming {
    BeforeArguments,
    AfterArguments
});
record!(ExecTarget {
    source: Source,
    path: String,
});
record!(HandlerInputs { handler: Handler, inputs: Vec<HandlerInput> });
record!(HandlerInput {
    binding: String,
    value: VarRef
});
choices!(Handler { Exit, Err });
record!(Observation { block: u64, instruction: Option<u64>, origin: Option<u64>, fact: ObservationKind });
tagged!(ObservationKind {
    Command { name: String, builtin: Builtin, checked: bool },
    CaptureStart { site: u64, transport: CaptureTransport, source: CaptureSource },
    CaptureEnd { site: u64, transport: CaptureTransport, target: VarRef },
    Pipeline { capture: PipelineCapture, checked: bool, suppressed: Vec<bool>, negated: Vec<bool> },
    PipelineFinish { site: u64, checked: bool, preserve_status: bool, verdict_joins: bool },
    RedirectPush { site: u64, checked: bool },
    RedirectPop { site: u64, fds: Vec<i32>, close: RedirectClose },
    ReadLine { target: VarRef, fd: i64 },
    ReadArray { target: VarRef, fd: i64 },
    SplitValue { target: VarRef },
    ArgvFill { target: VarRef, start: i64 },
    KeysFill { source: VarRef, target: VarRef },
    SliceFill { source: VarRef, target: VarRef },
    MatchInto { target: String, all: bool },
    MapFromArray { source: VarRef, target: VarRef, mode: i64, taint_off: bool },
    GlobFill { target: VarRef, checked: bool },
    LifetimeStart { target: VarRef, collection: bool },
    CollectionPublish { target: VarRef, source: VarRef, append_to: Option<VarRef> },
    Attest { target: VarRef, source: VarRef },
    AttestAll { source: VarRef, binders: Vec<VarRef>, is_map: bool, if_form: bool },
    AttestRetag { target: VarRef, source: VarRef },
    AttemptStart { inputs: Vec<VarRef> },
    AttemptEnd { failed: bool },
    RecoverGlobal { target: VarRef, sources: Vec<VarRef> },
    CheckedCompletion { check_status: bool },
    Fork {},
    ChildExit {},
});
choices!(CaptureTransport { Buffer, Memfd });
choices!(PipeTransport { Pipe });
record!(CaptureSource { source: Option<Source>, origin: Option<u64> });
tagged!(PipelineCapture {
    None {},
    Reader { site: u64 },
    Value { transport: PipeTransport, target: VarRef, source: CaptureSource },
});
choices!(RedirectClose {
    Restore,
    KeepOnSuccess,
    KeepAndBindOnSuccess
});
