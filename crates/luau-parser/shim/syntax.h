#pragma once

#include <cstddef>
#include <cstdint>

namespace shim
{

enum class TokenKind : uint32_t
{
    Code,
    LineComment,
    BlockComment,
};

struct Token
{
    TokenKind kind;
    uint32_t start;
    uint32_t end;
};

enum class NodeKind : uint32_t
{
    Block,
    Do,
    If,
    While,
    Repeat,
    NumericFor,
    GenericFor,
    Return,
    Jump,
    Local,
    Assignment,
    CallStatement,
    FunctionStatement,
    Class,
    TypeAlias,
    TypeFunction,

    Atom,
    Name,
    String,
    Group,
    RedundantGroup,
    Field,
    Method,
    Index,
    Call,
    Instantiate,
    Function,
    Table,
    NamedItem,
    KeyedItem,
    Unary,
    Binary,
    Cast,
    Conditional,
    InterpolatedString,
    ClassProperty,
    ClassMethod,

    TypeReference,
    TypeSingleton,
    TypeTable,
    TypeArray,
    TypeProperty,
    TypeIndexer,
    TypeCallback,
    Typeof,
    Union,
    Intersection,
    Optional,
    TypeGroup,
    TypePack,
    BareTypePack,
    VariadicPack,
    GenericPack,

    Verbatim,
};

struct Node
{
    NodeKind kind;
    uint32_t end;
    int32_t value;
    uint32_t offset;
};

constexpr uint32_t NO_LOCAL = UINT32_MAX;
constexpr uint32_t NO_CAST = UINT32_MAX;

struct Local
{
    uint32_t visibleFrom;
    uint32_t visibleUntil;
};

struct Name
{
    uint32_t offset;
    uint32_t local;
};

struct TypeSpan
{
    uint32_t start;
    uint32_t end;
    uint32_t castStart;
};

struct SyntaxError
{
    uint32_t line;
    uint32_t column;
    const char* message;
};

enum class Output : uint32_t
{
    Syntax,
    Scopes,
    Tree,
};

struct Parsed
{
    const Token* tokens = nullptr;
    size_t tokenCount = 0;
    const Node* nodes = nullptr;
    size_t nodeCount = 0;
    const Local* locals = nullptr;
    size_t localCount = 0;
    const Name* names = nullptr;
    size_t nameCount = 0;
    const TypeSpan* types = nullptr;
    size_t typeCount = 0;

    const uint8_t* tree = nullptr;
    size_t treeSize = 0;

    const SyntaxError* errors = nullptr;
    size_t errorCount = 0;
};

} // namespace shim
