//! Attributes, fields and methods of a parsed class file.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    name_index: u16,
    value: AttributeValue,
}

impl Attribute {
    /// Index of the `Utf8` constant holding this attribute's name.
    pub fn name_index(&self) -> u16 {
        self.name_index
    }

    pub fn value(&self) -> &AttributeValue {
        &self.value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AttributeValue {
    ConstantValue {
        /// Index of the `Utf8`/`Integer`/... constant holding the value.
        value_index: u16,
    },
    Code(Code),
    Exceptions(Exceptions),
    InnerClasses(Vec<InnerClassInfo>),
    EnclosingMethod {
        /// Index of the `Class` constant, or 0.
        class_index: u16,
        /// Index of the `NameAndType` constant, or 0.
        method_index: u16,
    },
    Synthetic,
    Signature {
        /// Index of the `Utf8` constant with the signature string.
        signature_index: u16,
    },
    SourceFile {
        /// Index of the `Utf8` constant with the file name.
        source_file_index: u16,
    },
    SourceDebugExtension {
        debug_extension: Vec<u8>,
    },
    LineNumberTable(LineNumberTable),
    LocalVariableTable(LocalVariableTable),
    LocalVariableTypeTable(LocalVariableTypeTable),
    Deprecated,
    RuntimeVisibleAnnotations(Vec<Annotation>),
    RuntimeInvisibleAnnotations(Vec<Annotation>),
    AnnotationDefault {
        value: AnnotationElementValue,
    },
    RuntimeVisibleParameterAnnotations(Vec<Vec<Annotation>>),
    RuntimeInvisibleParameterAnnotations(Vec<Vec<Annotation>>),
    RuntimeVisibleTypeAnnotations(TypeAnnotationsAttribute),
    RuntimeInvisibleTypeAnnotations(TypeAnnotationsAttribute),
    /// Classfile 52+.
    MethodParameters(MethodParametersAttribute),
    /// Classfile 50+.
    StackMapTable(StackMapTable),
    /// Classfile 51+.
    BootstrapMethods(BootstrapMethodsAttribute),
    /// Payload bytes of an attribute that is unknown or that did not parse to its exact length.
    Unknown(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InnerClassInfo {
    inner_class_info_index: u16,
    outer_class_info_index: u16,
    inner_name_index: u16,
    inner_class_access_flags: u16,
}

impl InnerClassInfo {
    pub fn inner_class_info_index(&self) -> u16 {
        self.inner_class_info_index
    }
    /// Index of the `Class` constant for the outer class (0 if none).
    pub fn outer_class_info_index(&self) -> u16 {
        self.outer_class_info_index
    }
    /// Index of the `Utf8` constant with the simple inner name (0 if anonymous).
    pub fn inner_name_index(&self) -> u16 {
        self.inner_name_index
    }
    pub fn inner_class_access_flags(&self) -> u16 {
        self.inner_class_access_flags
    }
}

/// The checked exceptions a method declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exceptions {
    classes: Vec<u16>,
}

impl Exceptions {
    /// Indices of the `Class` constants for the thrown types.
    pub fn classes(&self) -> &[u16] {
        &self.classes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    max_stack: u16,
    max_locals: u16,
    code: Vec<u8>,
    exception_table: Vec<ExceptionHandler>,
    attributes: Vec<Attribute>,
}

impl Code {
    /// Maximum operand stack depth, in slots.
    pub fn max_stack(&self) -> u16 {
        self.max_stack
    }
    /// Local variable slot count.
    pub fn max_locals(&self) -> u16 {
        self.max_locals
    }
    pub fn code(&self) -> &[u8] {
        &self.code
    }
    pub fn exception_table(&self) -> &[ExceptionHandler] {
        &self.exception_table
    }
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExceptionHandler {
    start_pc: u16,
    end_pc: u16,
    handler_pc: u16,
    catch_type: u16,
}

impl ExceptionHandler {
    /// First bytecode offset covered (inclusive).
    pub fn start_pc(&self) -> u16 {
        self.start_pc
    }
    /// End of the covered bytecode range, exclusive.
    pub fn end_pc(&self) -> u16 {
        self.end_pc
    }
    pub fn handler_pc(&self) -> u16 {
        self.handler_pc
    }
    /// Index of the `Class` constant for the caught type, or 0 to catch everything.
    pub fn catch_type(&self) -> u16 {
        self.catch_type
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineNumberEntry {
    start_pc: u16,
    line_number: u16,
}

impl LineNumberEntry {
    pub fn start_pc(&self) -> u16 {
        self.start_pc
    }
    pub fn line_number(&self) -> u16 {
        self.line_number
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineNumberTable {
    entries: Vec<LineNumberEntry>,
}

impl LineNumberTable {
    pub fn entries(&self) -> &[LineNumberEntry] {
        &self.entries
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalVariableEntry {
    start_pc: u16,
    length: u16,
    name_index: u16,
    descriptor_index: u16,
    index: u16,
}

impl LocalVariableEntry {
    pub fn start_pc(&self) -> u16 {
        self.start_pc
    }
    /// Length in bytecode offsets.
    pub fn length(&self) -> u16 {
        self.length
    }
    /// Index of the `Utf8` constant with the variable name.
    pub fn name_index(&self) -> u16 {
        self.name_index
    }
    /// Index of the `Utf8` constant with the descriptor, or the generic signature in a
    /// `LocalVariableTypeTable`.
    pub fn descriptor_index(&self) -> u16 {
        self.descriptor_index
    }
    /// The local variable slot index.
    pub fn index(&self) -> u16 {
        self.index
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalVariableTable {
    entries: Vec<LocalVariableEntry>,
}

impl LocalVariableTable {
    pub fn entries(&self) -> &[LocalVariableEntry] {
        &self.entries
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalVariableTypeTable {
    entries: Vec<LocalVariableEntry>,
}

impl LocalVariableTypeTable {
    pub fn entries(&self) -> &[LocalVariableEntry] {
        &self.entries
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationType {
    /// An uninitialized or dead slot.
    Top,
    Integer,
    Float,
    Double,
    Long,
    Null,
    UninitializedThis,
    Object {
        /// Index of the `Class` constant.
        name_index: u16,
    },
    /// A `new` not yet initialized.
    Uninitialized {
        /// Bytecode offset of the `new` instruction.
        offset: u16,
    },
}

impl VerificationType {
    pub fn tag(&self) -> u8 {
        match self {
            VerificationType::Top => 0,
            VerificationType::Integer => 1,
            VerificationType::Float => 2,
            VerificationType::Double => 3,
            VerificationType::Long => 4,
            VerificationType::Null => 5,
            VerificationType::UninitializedThis => 6,
            VerificationType::Object { .. } => 7,
            VerificationType::Uninitialized { .. } => 8,
        }
    }
}

/// Kept in its encoded form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackMapFrame {
    frame_type: u8,
    offset_delta: u16,
    locals: Vec<VerificationType>,
    stack: Vec<VerificationType>,
}

impl StackMapFrame {
    pub fn frame_type(&self) -> u8 {
        self.frame_type
    }
    /// The offset delta. For frame types below 128 it is derived from the type.
    pub fn offset_delta(&self) -> u16 {
        self.offset_delta
    }
    /// All locals of a full frame, or the added ones of an append frame. Empty for other types: a
    /// chop frame implies how many it drops by its type.
    pub fn locals(&self) -> &[VerificationType] {
        &self.locals
    }
    /// The stack entries: all of a full frame, or the single one of a one-item frame.
    pub fn stack(&self) -> &[VerificationType] {
        &self.stack
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackMapTable {
    frames: Vec<StackMapFrame>,
}

impl StackMapTable {
    pub fn frames(&self) -> &[StackMapFrame] {
        &self.frames
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    type_name_index: u16,
    elements: Vec<(u16, AnnotationElementValue)>,
}

impl Annotation {
    /// Index of the `Utf8` constant with the annotation type's field descriptor.
    pub fn type_name_index(&self) -> u16 {
        self.type_name_index
    }
    /// `(name_index, value)` pairs.
    pub fn elements(&self) -> &[(u16, AnnotationElementValue)] {
        &self.elements
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationElementValue {
    /// A primitive or `String` constant.
    Const {
        /// The value's type: one of `B C D F I J S Z s`.
        tag: u8,
        /// Index of the constant pool entry.
        value_index: u16,
    },
    EnumConst {
        /// Index of the `Utf8` constant with the enum type's field descriptor.
        type_name_index: u16,
        /// Index of the `Utf8` constant with the constant name.
        const_name_index: u16,
    },
    /// A class literal.
    ClassInfo {
        /// Index of the `Utf8` constant with the class's return descriptor.
        class_info_index: u16,
    },
    Annotation(Box<Annotation>),
    Array {
        values: Vec<AnnotationElementValue>,
    },
}

/// What a type annotation applies to (JVMS 4.7.20.1). Parsing fails on an unknown target type,
/// because its length is not known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeAnnotationTarget {
    /// `0x00`: class type parameter (`type_parameter_index`).
    ClassTypeParameter(u16),
    MethodTypeParameter(u16),
    ClassTypeParameterBound {
        parameter_ref: u8,
        bound_ref: u8,
    },
    MethodTypeParameterBound {
        parameter_ref: u8,
        bound_ref: u8,
    },
    /// `0x12`: class `extends` (supertype index).
    ClassExtends(u16),
    Field,
    MethodReturn,
    MethodReceiver,
    /// `0x16`: formal parameter index.
    FormalParameter(u16),
    /// `0x17`: throws clause index.
    Throws(u16),
    LocalVariable(Vec<LocalVariableTarget>),
    ResourceVariable(Vec<LocalVariableTarget>),
    /// `0x42`: catch clause index.
    Catch(u16),
    /// `0x43`: instanceof operand offset.
    InstanceOf(u16),
    /// `0x44`: new expression offset.
    New(u16),
    /// `0x45`: constructor reference offset.
    ConstructorReference(u16),
    /// `0x46`: method reference offset.
    MethodReference(u16),
    /// `0x47`: constructor invocation type argument (offset, arg index).
    ConstructorInvocationTypeArgument(u16, u8),
    MethodInvocationTypeArgument(u16, u8),
    ConstructorReferenceTypeArgument(u16, u8),
    MethodReferenceTypeArgument(u16, u8),
}

/// A bytecode range where a local or resource variable has the annotated type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalVariableTarget {
    start_pc: u16,
    length: u16,
    index: u16,
}

impl LocalVariableTarget {
    /// First bytecode offset in scope.
    pub fn start_pc(&self) -> u16 {
        self.start_pc
    }
    pub fn length(&self) -> u16 {
        self.length
    }
    /// Local variable slot.
    pub fn index(&self) -> u16 {
        self.index
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypePathStep {
    kind: u8,
    argument_index: u8,
}

impl TypePathStep {
    /// The step kind: 0 array element, 1 nested type, 2 wildcard bound, 3 type argument.
    pub fn kind(&self) -> u8 {
        self.kind
    }
    /// The type argument index; only meaningful for kind 3.
    pub fn argument_index(&self) -> u8 {
        self.argument_index
    }
}

/// An annotation on a use of a type (JVMS 4.7.20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAnnotation {
    target: TypeAnnotationTarget,
    type_path: Vec<TypePathStep>,
    annotation: Annotation,
}

impl TypeAnnotation {
    pub fn target(&self) -> &TypeAnnotationTarget {
        &self.target
    }
    /// Which part of a compound type is annotated.
    pub fn type_path(&self) -> &[TypePathStep] {
        &self.type_path
    }
    /// The annotation itself.
    pub fn annotation(&self) -> &Annotation {
        &self.annotation
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeAnnotationsAttribute {
    annotations: Vec<TypeAnnotation>,
}

impl TypeAnnotationsAttribute {
    pub fn annotations(&self) -> &[TypeAnnotation] {
        &self.annotations
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MethodParameterInfo {
    access_flags: u16,
    name_index: u16,
}

impl MethodParameterInfo {
    /// The parameter's access flags (final, synthetic, mandated).
    pub fn access_flags(&self) -> u16 {
        self.access_flags
    }
    /// Index of the `Utf8` constant with the parameter name (0 if unnamed).
    pub fn name_index(&self) -> u16 {
        self.name_index
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodParametersAttribute {
    parameters: Vec<MethodParameterInfo>,
}

impl MethodParametersAttribute {
    pub fn parameters(&self) -> &[MethodParameterInfo] {
        &self.parameters
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapMethod {
    bootstrap_method_ref: u16,
    arguments: Vec<u16>,
}

impl BootstrapMethod {
    /// Index of the `MethodHandle` constant for the bootstrap method.
    pub fn bootstrap_method_ref(&self) -> u16 {
        self.bootstrap_method_ref
    }
    /// Constant pool indices.
    pub fn arguments(&self) -> &[u16] {
        &self.arguments
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapMethodsAttribute {
    methods: Vec<BootstrapMethod>,
}

impl BootstrapMethodsAttribute {
    pub fn methods(&self) -> &[BootstrapMethod] {
        &self.methods
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldInfo {
    access_flags: u16,
    name_index: u16,
    descriptor_index: u16,
    field_type: crate::descriptor::Type,
    attributes: Vec<Attribute>,
}

impl FieldInfo {
    pub fn access_flags(&self) -> u16 {
        self.access_flags
    }
    /// Index of the `Utf8` constant with the field name.
    pub fn name_index(&self) -> u16 {
        self.name_index
    }
    /// Index of the `Utf8` constant with the field descriptor.
    pub fn descriptor_index(&self) -> u16 {
        self.descriptor_index
    }
    pub fn field_type(&self) -> &crate::descriptor::Type {
        &self.field_type
    }
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodInfo {
    access_flags: u16,
    name_index: u16,
    descriptor_index: u16,
    method_descriptor: crate::descriptor::MethodDescriptor,
    attributes: Vec<Attribute>,
}

impl MethodInfo {
    pub fn access_flags(&self) -> u16 {
        self.access_flags
    }
    /// Index of the `Utf8` constant with the method name.
    pub fn name_index(&self) -> u16 {
        self.name_index
    }
    /// Index of the `Utf8` constant with the method descriptor.
    pub fn descriptor_index(&self) -> u16 {
        self.descriptor_index
    }
    pub fn method_descriptor(&self) -> &crate::descriptor::MethodDescriptor {
        &self.method_descriptor
    }
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }
}

/// Constructors for the parser. They are private so that nobody can build a value the writer would
/// serialize wrongly, such as a frame that does not match its type.
#[doc(hidden)]
pub(crate) mod __private {
    use super::*;

    pub fn attribute(name_index: u16, value: AttributeValue) -> Attribute {
        Attribute { name_index, value }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn code(
        max_stack: u16,
        max_locals: u16,
        code: Vec<u8>,
        exception_table: Vec<ExceptionHandler>,
        attributes: Vec<Attribute>,
    ) -> Code {
        Code {
            max_stack,
            max_locals,
            code,
            exception_table,
            attributes,
        }
    }

    pub fn exception_handler(
        start_pc: u16,
        end_pc: u16,
        handler_pc: u16,
        catch_type: u16,
    ) -> ExceptionHandler {
        ExceptionHandler {
            start_pc,
            end_pc,
            handler_pc,
            catch_type,
        }
    }

    pub fn inner_class_info(
        inner: u16,
        outer: u16,
        name: u16,
        flags: u16,
    ) -> InnerClassInfo {
        InnerClassInfo {
            inner_class_info_index: inner,
            outer_class_info_index: outer,
            inner_name_index: name,
            inner_class_access_flags: flags,
        }
    }

    pub fn exceptions(classes: Vec<u16>) -> Exceptions {
        Exceptions { classes }
    }

    pub fn line_number_table(entries: Vec<LineNumberEntry>) -> LineNumberTable {
        LineNumberTable { entries }
    }

    pub fn line_number_entry(start_pc: u16, line_number: u16) -> LineNumberEntry {
        LineNumberEntry {
            start_pc,
            line_number,
        }
    }

    pub fn local_variable_table(entries: Vec<LocalVariableEntry>) -> LocalVariableTable {
        LocalVariableTable { entries }
    }

    pub fn local_variable_type_table(entries: Vec<LocalVariableEntry>) -> LocalVariableTypeTable {
        LocalVariableTypeTable { entries }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn local_variable_entry(
        start_pc: u16,
        length: u16,
        name_index: u16,
        descriptor_index: u16,
        index: u16,
    ) -> LocalVariableEntry {
        LocalVariableEntry {
            start_pc,
            length,
            name_index,
            descriptor_index,
            index,
        }
    }

    pub fn stack_map_table(frames: Vec<StackMapFrame>) -> StackMapTable {
        StackMapTable { frames }
    }

    pub fn stack_map_frame(
        frame_type: u8,
        offset_delta: u16,
        locals: Vec<VerificationType>,
        stack: Vec<VerificationType>,
    ) -> StackMapFrame {
        StackMapFrame {
            frame_type,
            offset_delta,
            locals,
            stack,
        }
    }

    pub fn annotation(type_name_index: u16, elements: Vec<(u16, AnnotationElementValue)>) -> Annotation {
        Annotation {
            type_name_index,
            elements,
        }
    }

    pub fn type_annotations(annotations: Vec<TypeAnnotation>) -> TypeAnnotationsAttribute {
        TypeAnnotationsAttribute { annotations }
    }

    pub fn type_annotation(
        target: TypeAnnotationTarget,
        type_path: Vec<TypePathStep>,
        annotation: Annotation,
    ) -> TypeAnnotation {
        TypeAnnotation {
            target,
            type_path,
            annotation,
        }
    }

    pub fn type_path_step(kind: u8, argument_index: u8) -> TypePathStep {
        TypePathStep {
            kind,
            argument_index,
        }
    }

    pub fn local_variable_target(start_pc: u16, length: u16, index: u16) -> LocalVariableTarget {
        LocalVariableTarget {
            start_pc,
            length,
            index,
        }
    }

    pub fn method_parameters(parameters: Vec<MethodParameterInfo>) -> MethodParametersAttribute {
        MethodParametersAttribute { parameters }
    }

    pub fn method_parameter_info(access_flags: u16, name_index: u16) -> MethodParameterInfo {
        MethodParameterInfo {
            access_flags,
            name_index,
        }
    }

    pub fn bootstrap_methods(methods: Vec<BootstrapMethod>) -> BootstrapMethodsAttribute {
        BootstrapMethodsAttribute { methods }
    }

    pub fn bootstrap_method(bootstrap_method_ref: u16, arguments: Vec<u16>) -> BootstrapMethod {
        BootstrapMethod {
            bootstrap_method_ref,
            arguments,
        }
    }

    pub fn field_info(
        access_flags: u16,
        name_index: u16,
        descriptor_index: u16,
        field_type: crate::descriptor::Type,
        attributes: Vec<Attribute>,
    ) -> FieldInfo {
        FieldInfo {
            access_flags,
            name_index,
            descriptor_index,
            field_type,
            attributes,
        }
    }

    pub fn method_info(
        access_flags: u16,
        name_index: u16,
        descriptor_index: u16,
        method_descriptor: crate::descriptor::MethodDescriptor,
        attributes: Vec<Attribute>,
    ) -> MethodInfo {
        MethodInfo {
            access_flags,
            name_index,
            descriptor_index,
            method_descriptor,
            attributes,
        }
    }
}