// The tokens and syntax nodes that the formatter reads. They mirror
// src/parser.rs; keep the two in step.

#pragma once

#include <cstddef>
#include <cstdint>

namespace tempr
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
    uint32_t depth;
    int32_t value;
    uint32_t offset;
};

struct Parsed
{
    const Token* tokens = nullptr;
    size_t tokenCount = 0;
    const Node* nodes = nullptr;
    size_t nodeCount = 0;

    const char* error = nullptr;
    uint32_t errorLine = 0;
    uint32_t errorColumn = 0;
};

} // namespace tempr
