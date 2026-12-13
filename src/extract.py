"""libclang frontend: classify direct, one-dimensional counted loops."""
import sys
import json
import re
from pathlib import Path
from clang.cindex import CursorKind as K, Index, TypeKind, StorageClass

def tokens(c):
    return [t.spelling for t in c.get_tokens()]

def compact(c):
    return "".join(tokens(c))

def lower(fn, loop, var, reads, writes):
    """Closed, unsigned 32-bit pointwise IR. Never splice C text into HDL."""
    if fn.kind != K.FUNCTION_DECL or len(reads) != 2 or len(writes) != 1 or set(reads) & set(writes):
        return None
    if fn.result_type.kind != TypeKind.VOID:
        return None
    body = [x for x in fn.get_children() if x.kind == K.COMPOUND_STMT]
    if len(body) != 1 or list(body[0].get_children()) != [loop]:
        return None
    children = list(loop.get_children())
    if len(children) != 4:
        return None
    args = {a.spelling:a for a in fn.get_arguments()}
    buffers = sorted(reads)
    output = next(iter(writes))
    if len(args) != 4 or not set(buffers + [output]) <= args.keys():
        return None
    count = next(iter(args.keys() - set(buffers + [output])))
    if args[count].type.get_canonical().kind not in (TypeKind.INT,TypeKind.UINT,TypeKind.LONG,TypeKind.ULONG,TypeKind.ULONGLONG,TypeKind.LONGLONG):
        return None
    if compact(children[1]) != var + "<" + count or var in args:
        return None
    for name in buffers + [output]:
        t = args[name].type.get_canonical()
        if t.kind != TypeKind.POINTER or t.get_pointee().kind != TypeKind.UINT or t.get_pointee().is_volatile_qualified():
            return None
    stmt = children[-1]
    if stmt.kind == K.COMPOUND_STMT:
        statements = list(stmt.get_children())
        if len(statements) != 1:
            return None
        stmt = statements[0]
    if stmt.kind != K.BINARY_OPERATOR:
        return None
    def binary(c):
        left,right = c.get_children()
        op = [t.spelling for t in c.get_tokens()
              if left.extent.end.offset <= t.location.offset < right.extent.start.offset]
        if len(op)!=1:
            raise ValueError
        return left,op[0],right
    def expr(c, depth=0):
        if depth>20 or c.type.get_canonical().kind != TypeKind.UINT or c.type.get_size()!=4:
            raise ValueError
        if c.kind in (K.UNEXPOSED_EXPR,K.PAREN_EXPR):
            child, = c.get_children()
            return expr(child,depth+1)
        if c.kind == K.ARRAY_SUBSCRIPT_EXPR:
            base,index = c.get_children()
            if compact(index)!=var:
                raise ValueError
            return {"port":buffers.index(compact(base))}
        if c.kind == K.INTEGER_LITERAL:
            token = compact(c)
            if not re.fullmatch(r"(0[xX][0-9a-fA-F]+|[1-9][0-9]*|0)[uU]",token):
                raise ValueError
            return {"constant":int(token[:-1],0)}
        if c.kind == K.BINARY_OPERATOR:
            a,op,b = binary(c)
            if op in ("+", "-", "^", "&", "|"):
                return {"op":op,"a":expr(a,depth+1),"b":expr(b,depth+1)}
        raise ValueError
    try:
        lhs,op,rhs = binary(stmt)
        if op!="=" or compact(lhs)!=f"{output}[{var}]":
            return None
        return dict(inputs=buffers,output=output,tree=expr(rhs))
    except ValueError:
        return None


def inspect(fn, loop, ordinal):
    nodes = list(loop.get_children())
    issues = set()
    reads, writes, state = {}, {}, {}
    ops = 0
    header = compact(loop).split(")", 1)[0] + ")"
    match = re.fullmatch(r"for\((?:unsignedint|unsigned|int|size_t|long|auto)([a-zA-Z_]\w*)=0;\1<(?:\d+|[a-zA-Z_]\w*);(?:\+\+\1|\1\+\+)\)", header)
    var = match.group(1) if match else None
    if not match:
        issues.add("Expected a zero-based, unit-stride i < n loop")
    if not nodes:
        issues.add("No loop body")
    params = {p.spelling for p in fn.get_arguments()}
    def visit(c, mode="r"):
        nonlocal ops
        k = c.kind
        ch = list(c.get_children())
        if k in (K.FOR_STMT, K.WHILE_STMT, K.DO_STMT, K.CXX_FOR_RANGE_STMT):
            issues.add("Nested iteration requires a separate schedule")
        if k in (K.IF_STMT, K.SWITCH_STMT, K.CONDITIONAL_OPERATOR, K.BREAK_STMT,
                 K.CONTINUE_STMT, K.GOTO_STMT, K.RETURN_STMT):
            issues.add("Data-dependent control flow")
        if k in (K.CALL_EXPR, K.MEMBER_REF_EXPR, K.ASM_STMT):
            issues.add("Opaque operation or call")
        if c.type.is_volatile_qualified():
            issues.add("Volatile memory")
        if k in (K.BINARY_OPERATOR, K.COMPOUND_ASSIGNMENT_OPERATOR) and len(ch)==2:
            gap = [t.spelling for t in c.get_tokens()
                   if ch[0].extent.end.offset <= t.location.offset < ch[1].extent.start.offset]
            op = gap[0] if len(gap)==1 else "?"
            if op == "?":
                issues.add("Operator hidden by macro or unsupported syntax")
            if op != "=":
                ops += 1
            if op in ("&&", "||"):
                issues.add("Short-circuit control flow")
            if op == "=" or k == K.COMPOUND_ASSIGNMENT_OPERATOR:
                lhs = ch[0]
                if lhs.kind == K.DECL_REF_EXPR:
                    ref = lhs.referenced
                    if ref is None or ref.location.offset < loop.extent.start.offset:
                        if op == "+=" and c.type.get_canonical().kind in (
                                TypeKind.UINT, TypeKind.ULONG, TypeKind.ULONGLONG):
                            state[lhs.spelling] = c.type.get_size()
                        else:
                            issues.add("Loop-carried scalar state")
                    elif lhs.spelling == var:
                        issues.add("Induction variable modified in body")
                elif lhs.kind != K.ARRAY_SUBSCRIPT_EXPR:
                    issues.add("Unsupported write target")
                visit(lhs, "w" if op == "=" else "rw")
                visit(ch[1])
                return
        if k == K.UNARY_OPERATOR and any(x in tokens(c) for x in ("++","--","*","&")):
            issues.add("Pointer operation or mutation")
        if k == K.ARRAY_SUBSCRIPT_EXPR and len(ch)==2:
            name, idx = map(compact, ch)
            if name not in params or not re.fullmatch(r"\w+", name):
                issues.add("Non-parameter or multidimensional buffer")
            if c.type.is_volatile_qualified():
                issues.add("Volatile memory")
            if idx != var:
                issues.add("Indirect or shifted index; check dependencies")
            width = c.type.get_size()
            if c.type.get_canonical().kind in (TypeKind.POINTER,TypeKind.RECORD):
                issues.add("Unsupported buffer element type")
            if width <= 0:
                issues.add("Unknown element width")
            if "r" in mode:
                reads[name] = max(width, 0)
            if "w" in mode:
                writes[name] = max(width, 0)
            return
        if k == K.VAR_DECL and c.storage_class == StorageClass.STATIC:
            issues.add("Static state across iterations")
        if k == K.DECL_REF_EXPR and c.referenced and c.referenced.kind == K.VAR_DECL:
            if c.referenced.location.offset < loop.extent.start.offset and c.spelling not in state:
                issues.add("External scalar or global state")
        if k == K.DECL_REF_EXPR and c.type.get_canonical().kind == TypeKind.POINTER:
            issues.add("Pointer outside direct array indexing")
        for item in ch:
            visit(item)
    if nodes:
        visit(nodes[-1])
    if not reads or not (writes or state):
        issues.add("No supported input/output path")
    if state:
        refs = [c.spelling for c in nodes[-1].walk_preorder() if c.kind == K.DECL_REF_EXPR]
        if writes or len(state)!=1 or any(refs.count(key)!=1 for key in state):
            issues.add("Reduction has additional state uses")
    name = fn.spelling
    return dict(rtl=lower(fn,loop,var,reads,writes) if not issues and not state else None, key=f"{name}:{loop.location.line}", name=name, line=loop.location.line,
                column=loop.location.column, ordinal=ordinal, reads=reads, writes=writes,
                scalar_bytes=sum(state.values()), ops=ops, issues=sorted(issues),
                kind="review" if issues else ("reduction" if state else "stream"))

def analyze(path, flags):
    src = Path(path).resolve(strict=True)
    args = ["-std=c11"] if src.suffix == ".c" else ["-x","c++","-std=c++17"]
    unit = Index.create().parse(str(src), args=args+flags)
    errors = [str(d) for d in unit.diagnostics if d.severity >= 3]
    if errors:
        raise ValueError("\n".join(errors[:5]))
    rows = []
    def walk(c, fn=None):
        if c.location.file and Path(c.location.file.name) != src:
            return
        if c.kind in (K.FUNCTION_DECL,K.CXX_METHOD,K.FUNCTION_TEMPLATE):
            fn = c
        if fn is not None and c.kind == K.FOR_STMT:
            row = inspect(fn,c,len(rows))
            if any(r["key"] == row["key"] for r in rows):
                row["key"] += ":"+str(row["column"])
            rows.append(row)
        for node in c.get_children():
            walk(node, fn)
    walk(unit.cursor)
    if not rows:
        raise ValueError("No for loops in the selected translation unit")
    return rows

if __name__ == "__main__":
    try:
        print(json.dumps(analyze(sys.argv[1],sys.argv[2:])))
    except Exception as exc:
        sys.exit(str(exc))
