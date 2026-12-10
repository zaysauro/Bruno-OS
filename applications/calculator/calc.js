// BRUNO Calculator engine — safe recursive-descent parser (no eval).
// Grammar:
//   expr    := term (('+'|'-') term)*
//   term    := unary (('*'|'/') unary)*
//   unary   := ('-'|'+') unary | power
//   power   := postfix ('^' unary)?          (right-associative)
//   postfix := primary ('%' | '!')*
//   primary := number | constant | func '(' expr ')' | '(' expr ')'
// Accepts both "," and "." as decimal separator, and × ÷ − as operators.
.pragma library

var FUNCS = {
    "sqrt": Math.sqrt, "√": Math.sqrt,
    "sin": function (x) { return Math.sin(degrees ? x * Math.PI / 180 : x) },
    "cos": function (x) { return Math.cos(degrees ? x * Math.PI / 180 : x) },
    "tan": function (x) { return Math.tan(degrees ? x * Math.PI / 180 : x) },
    "ln": Math.log, "log": function (x) { return Math.log10(x) },
    "abs": Math.abs, "exp": Math.exp
};
var CONSTS = { "pi": Math.PI, "π": Math.PI, "e": Math.E };
var degrees = false;

function setDegrees(d) { degrees = !!d }

function tokenize(src) {
    var s = src.replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-").replace(/\s+/g, "");
    var tokens = [];
    var i = 0;
    while (i < s.length) {
        var c = s[i];
        if (/[0-9.,]/.test(c)) {
            var j = i;
            while (j < s.length && /[0-9.,]/.test(s[j])) j++;
            var mant = s.slice(i, j);
            // Scientific notation: 1,5e+18 / 2e3 (but "2e" alone is 2·e).
            var m = /^e[+-]?[0-9]+/i.exec(s.slice(j));
            if (m) j += m[0].length;
            var raw = mant;
            // Thousands separators are not supported; exactly one decimal mark allowed.
            if ((raw.match(/[.,]/g) || []).length > 1) throw new Error("Número inválido: " + raw);
            var n = parseFloat(raw.replace(",", ".") + (m ? m[0] : ""));
            if (isNaN(n)) throw new Error("Número inválido: " + raw);
            tokens.push({ t: "num", v: n });
            i = j;
        } else if (/[a-zπ√]/i.test(c)) {
            var k = i;
            if (c === "π" || c === "√") k++;
            else while (k < s.length && /[a-z0-9]/i.test(s[k])) k++;
            tokens.push({ t: "id", v: s.slice(i, k).toLowerCase() });
            i = k;
        } else if ("+-*/^()%!".indexOf(c) >= 0) {
            tokens.push({ t: "op", v: c });
            i++;
        } else {
            throw new Error("Símbolo inesperado: " + c);
        }
    }
    return tokens;
}

function Parser(tokens) { this.tk = tokens; this.p = 0 }
Parser.prototype.peek = function () { return this.tk[this.p] };
Parser.prototype.isOp = function (v) { var t = this.peek(); return t && t.t === "op" && t.v === v };
Parser.prototype.next = function () { return this.tk[this.p++] };
Parser.prototype.expect = function (v) {
    if (!this.isOp(v)) throw new Error("Esperado '" + v + "'");
    this.p++;
};
Parser.prototype.expr = function () {
    var v = this.term();
    while (this.isOp("+") || this.isOp("-")) {
        var op = this.next().v;
        var r = this.term();
        v = op === "+" ? v + r : v - r;
    }
    return v;
};
Parser.prototype.term = function () {
    var v = this.unary();
    for (;;) {
        if (this.isOp("*") || this.isOp("/")) {
            var op = this.next().v;
            var r = this.unary();
            if (op === "/" && r === 0) throw new Error("Divisão por zero");
            v = op === "*" ? v * r : v / r;
        } else if (this.peek() && (this.peek().t === "num" || this.peek().t === "id" || this.isOp("("))) {
            v = v * this.unary(); // implicit multiplication: 2π, 3(4+1)
        } else {
            return v;
        }
    }
};
Parser.prototype.unary = function () {
    if (this.isOp("-")) { this.p++; return -this.unary() }
    if (this.isOp("+")) { this.p++; return this.unary() }
    return this.power();
};
Parser.prototype.power = function () {
    var base = this.postfix();
    if (this.isOp("^")) { this.p++; return Math.pow(base, this.unary()) }
    return base;
};
Parser.prototype.postfix = function () {
    var v = this.primary();
    for (;;) {
        if (this.isOp("%")) { this.p++; v = v / 100 }
        else if (this.isOp("!")) { this.p++; v = factorial(v) }
        else return v;
    }
};
Parser.prototype.primary = function () {
    var t = this.next();
    if (!t) throw new Error("Expressão incompleta");
    if (t.t === "num") return t.v;
    if (t.t === "op" && t.v === "(") {
        var v = this.expr();
        this.expect(")");
        return v;
    }
    if (t.t === "id") {
        if (FUNCS.hasOwnProperty(t.v)) {
            var arg;
            if (this.isOp("(")) { this.p++; arg = this.expr(); this.expect(")") }
            else arg = this.postfix(); // √9, sin 30
            return FUNCS[t.v](arg);
        }
        if (CONSTS.hasOwnProperty(t.v)) return CONSTS[t.v];
        throw new Error("Função desconhecida: " + t.v);
    }
    throw new Error("Símbolo inesperado: " + t.v);
};

function factorial(n) {
    if (n < 0 || Math.floor(n) !== n) throw new Error("Fatorial só de inteiros ≥ 0");
    if (n > 170) return Infinity;
    var r = 1;
    for (var i = 2; i <= n; i++) r *= i;
    return r;
}

// Evaluates an expression. Returns a Number; throws Error with a Portuguese message.
function evaluate(src) {
    if (!src || !String(src).trim()) throw new Error("Expressão vazia");
    var p = new Parser(tokenize(String(src)));
    var v = p.expr();
    if (p.p < p.tk.length) throw new Error("Símbolo inesperado: " + p.peek().v);
    if (!isFinite(v)) throw new Error(isNaN(v) ? "Resultado indefinido" : "Resultado muito grande");
    return v;
}

// Formats a number for display (pt-BR decimal comma, up to 12 significant digits).
function format(v) {
    if (v === 0) return "0";
    var a = Math.abs(v);
    var s;
    if (a >= 1e15 || a < 1e-9) s = v.toExponential(8).replace(/\.?0+e/, "e");
    else s = String(parseFloat(v.toPrecision(12)));
    return s.replace(".", ",");
}
