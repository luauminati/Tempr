#include "tree.h"

#include <cstring>
#include <unordered_map>

using namespace Luau;

namespace shim
{

namespace
{

enum class ExprTag : uint8_t
{
    Nil,
    Boolean,
    Number,
    Integer,
    String,
    Local,
    Global,
    Varargs,
    Group,
    Unary,
    Binary,
    IndexName,
    IndexExpr,
    Call,
    Function,
    Table,
    IfElse,
    TypeAssertion,
    InterpolatedString,
    Instantiate,
    Other,
};

enum class StatTag : uint8_t
{
    Block,
    Local,
    Assign,
    CompoundAssign,
    Expression,
    Return,
    If,
    While,
    Repeat,
    NumericFor,
    GenericFor,
    LocalFunction,
    Function,
    Break,
    Continue,
    TypeDeclaration,
    Other,
};

constexpr uint8_t UnknownOperator = 255;

uint8_t unaryCode(AstExprUnary::Op op)
{
    switch (op)
    {
    case AstExprUnary::Op::Not:
        return 0;
    case AstExprUnary::Op::Minus:
        return 1;
    case AstExprUnary::Op::Len:
        return 2;
    }
    return UnknownOperator;
}

uint8_t binaryCode(AstExprBinary::Op op)
{
    switch (op)
    {
    case AstExprBinary::Add:
        return 0;
    case AstExprBinary::Sub:
        return 1;
    case AstExprBinary::Mul:
        return 2;
    case AstExprBinary::Div:
        return 3;
    case AstExprBinary::FloorDiv:
        return 4;
    case AstExprBinary::Mod:
        return 5;
    case AstExprBinary::Pow:
        return 6;
    case AstExprBinary::Concat:
        return 7;
    case AstExprBinary::CompareEq:
        return 8;
    case AstExprBinary::CompareNe:
        return 9;
    case AstExprBinary::CompareLt:
        return 10;
    case AstExprBinary::CompareLe:
        return 11;
    case AstExprBinary::CompareGt:
        return 12;
    case AstExprBinary::CompareGe:
        return 13;
    case AstExprBinary::And:
        return 14;
    case AstExprBinary::Or:
        return 15;
    default:
        return UnknownOperator;
    }
}

class Writer
{
public:
    std::vector<uint8_t> bytes;

    void u8(uint8_t value)
    {
        bytes.push_back(value);
    }

    void u32(uint32_t value)
    {
        for (int shift = 0; shift < 32; shift += 8)
            bytes.push_back(uint8_t(value >> shift));
    }

    void u64(uint64_t value)
    {
        for (int shift = 0; shift < 64; shift += 8)
            bytes.push_back(uint8_t(value >> shift));
    }

    void flag(bool value)
    {
        u8(value ? 1 : 0);
    }

    void data(const char* value, size_t size)
    {
        u32(uint32_t(size));
        bytes.insert(bytes.end(), value, value + size);
    }

    void name(AstName value)
    {
        data(value.value ? value.value : "", value.value ? strlen(value.value) : 0);
    }

    void location(const Location& value)
    {
        u32(value.begin.line);
        u32(value.begin.column);
        u32(value.end.line);
        u32(value.end.column);
    }

    // A local is written in full where it is first seen and by index after.
    void local(AstLocal* value)
    {
        auto [entry, first] = locals.try_emplace(value, uint32_t(locals.size()));
        u32(entry->second);

        if (first)
        {
            name(value->name);
            location(value->location);
        }
    }

    void locals_of(const AstArray<AstLocal*>& values)
    {
        u32(uint32_t(values.size));
        for (AstLocal* value : values)
            local(value);
    }

    void expressions(const AstArray<AstExpr*>& values)
    {
        u32(uint32_t(values.size));
        for (AstExpr* value : values)
            expression(value);
    }

    void optionalLocal(AstLocal* value)
    {
        flag(value != nullptr);
        if (value)
            local(value);
    }

    void optionalExpression(AstExpr* value)
    {
        flag(value != nullptr);
        if (value)
            expression(value);
    }

    void expression(AstExpr* node)
    {
        if (node->is<AstExprConstantNil>())
            return tag(ExprTag::Nil, node);

        if (auto value = node->as<AstExprConstantBool>())
        {
            tag(ExprTag::Boolean, node);
            return flag(value->value);
        }

        if (auto value = node->as<AstExprConstantNumber>())
        {
            uint64_t bits;
            static_assert(sizeof(bits) == sizeof(value->value));
            memcpy(&bits, &value->value, sizeof(bits));

            tag(ExprTag::Number, node);
            return u64(bits);
        }

        if (auto value = node->as<AstExprConstantInteger>())
        {
            tag(ExprTag::Integer, node);
            return u64(uint64_t(value->value));
        }

        if (auto value = node->as<AstExprConstantString>())
        {
            tag(ExprTag::String, node);
            return data(value->value.data, value->value.size);
        }

        if (auto value = node->as<AstExprLocal>())
        {
            tag(ExprTag::Local, node);
            return local(value->local);
        }

        if (auto value = node->as<AstExprGlobal>())
        {
            tag(ExprTag::Global, node);
            return name(value->name);
        }

        if (node->is<AstExprVarargs>())
            return tag(ExprTag::Varargs, node);

        if (auto value = node->as<AstExprGroup>())
        {
            tag(ExprTag::Group, node);
            return expression(value->expr);
        }

        if (auto value = node->as<AstExprUnary>())
        {
            tag(ExprTag::Unary, node);
            u8(unaryCode(value->op));
            return expression(value->expr);
        }

        if (auto value = node->as<AstExprBinary>())
        {
            tag(ExprTag::Binary, node);
            u8(binaryCode(value->op));
            expression(value->left);
            return expression(value->right);
        }

        if (auto value = node->as<AstExprIndexName>())
        {
            tag(ExprTag::IndexName, node);
            expression(value->expr);
            name(value->index);
            location(value->indexLocation);
            return flag(value->op == ':');
        }

        if (auto value = node->as<AstExprIndexExpr>())
        {
            tag(ExprTag::IndexExpr, node);
            expression(value->expr);
            return expression(value->index);
        }

        if (auto value = node->as<AstExprCall>())
        {
            tag(ExprTag::Call, node);
            expression(value->func);
            expressions(value->args);
            return flag(value->self);
        }

        if (auto value = node->as<AstExprFunction>())
            return function(value);

        if (auto value = node->as<AstExprTable>())
        {
            tag(ExprTag::Table, node);
            u32(uint32_t(value->items.size));

            for (const AstExprTable::Item& item : value->items)
            {
                optionalExpression(item.key);
                expression(item.value);
            }
            return;
        }

        if (auto value = node->as<AstExprIfElse>(); value && !value->conditionLocal)
        {
            tag(ExprTag::IfElse, node);
            expression(value->condition);
            expression(value->trueExpr);
            return expression(value->falseExpr);
        }

        if (auto value = node->as<AstExprTypeAssertion>())
        {
            tag(ExprTag::TypeAssertion, node);
            return expression(value->expr);
        }

        if (auto value = node->as<AstExprInterpString>())
        {
            tag(ExprTag::InterpolatedString, node);
            u32(uint32_t(value->strings.size));
            for (const AstArray<char>& text : value->strings)
                data(text.data, text.size);
            return expressions(value->expressions);
        }

        if (auto value = node->as<AstExprInstantiate>())
        {
            tag(ExprTag::Instantiate, node);
            return expression(value->expr);
        }

        tag(ExprTag::Other, node);
    }

    void function(AstExprFunction* node)
    {
        tag(ExprTag::Function, node);

        optionalLocal(node->self);

        locals_of(node->args);
        flag(node->vararg);
        block(node->body);
        name(node->debugname);
    }

    void block(AstStatBlock* node)
    {
        statement(node);
    }

    void statement(AstStat* node)
    {
        if (auto value = node->as<AstStatBlock>())
        {
            tag(StatTag::Block, node);
            u32(uint32_t(value->body.size));
            for (AstStat* child : value->body)
                statement(child);
            return;
        }

        if (auto value = node->as<AstStatLocal>())
        {
            tag(StatTag::Local, node);
            locals_of(value->vars);
            return expressions(value->values);
        }

        if (auto value = node->as<AstStatAssign>())
        {
            tag(StatTag::Assign, node);
            expressions(value->vars);
            return expressions(value->values);
        }

        if (auto value = node->as<AstStatCompoundAssign>())
        {
            tag(StatTag::CompoundAssign, node);
            u8(binaryCode(value->op));
            expression(value->var);
            return expression(value->value);
        }

        if (auto value = node->as<AstStatExpr>())
        {
            tag(StatTag::Expression, node);
            return expression(value->expr);
        }

        if (auto value = node->as<AstStatReturn>())
        {
            tag(StatTag::Return, node);
            return expressions(value->list);
        }

        if (auto value = node->as<AstStatIf>())
        {
            tag(StatTag::If, node);
            optionalLocal(value->conditionLocal);
            expression(value->condition);
            block(value->thenbody);
            flag(value->elsebody != nullptr);
            if (value->elsebody)
                statement(value->elsebody);
            return;
        }

        if (auto value = node->as<AstStatWhile>())
        {
            tag(StatTag::While, node);
            expression(value->condition);
            return block(value->body);
        }

        if (auto value = node->as<AstStatRepeat>())
        {
            tag(StatTag::Repeat, node);
            block(value->body);
            return expression(value->condition);
        }

        if (auto value = node->as<AstStatFor>())
        {
            tag(StatTag::NumericFor, node);
            local(value->var);
            expression(value->from);
            expression(value->to);
            optionalExpression(value->step);
            return block(value->body);
        }

        if (auto value = node->as<AstStatForIn>())
        {
            tag(StatTag::GenericFor, node);
            locals_of(value->vars);
            expressions(value->values);
            return block(value->body);
        }

        if (auto value = node->as<AstStatLocalFunction>())
        {
            tag(StatTag::LocalFunction, node);
            local(value->name);
            return function(value->func);
        }

        if (auto value = node->as<AstStatFunction>())
        {
            tag(StatTag::Function, node);
            expression(value->name);
            return function(value->func);
        }

        if (node->is<AstStatBreak>())
            return tag(StatTag::Break, node);

        if (node->is<AstStatContinue>())
            return tag(StatTag::Continue, node);

        if (node->is<AstStatTypeAlias>() || node->is<AstStatTypeFunction>())
            return tag(StatTag::TypeDeclaration, node);

        tag(StatTag::Other, node);
    }

private:
    std::unordered_map<AstLocal*, uint32_t> locals;

    void tag(ExprTag value, AstNode* node)
    {
        u8(uint8_t(value));
        location(node->location);
    }

    void tag(StatTag value, AstNode* node)
    {
        u8(uint8_t(value));
        location(node->location);
    }
};

} // namespace

std::vector<uint8_t> writeTree(AstStatBlock* root)
{
    Writer writer;
    writer.block(root);

    return std::move(writer.bytes);
}

} // namespace shim
