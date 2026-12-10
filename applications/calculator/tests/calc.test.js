// Runs the calculator engine tests under Node.js:  node tests/calc.test.js
const fs = require("fs");
const path = require("path");
const src = fs.readFileSync(path.join(__dirname, "..", "calc.js"), "utf8").replace(".pragma library", "");
const calc = new Function(src + "; return { evaluate, format, setDegrees };")();

let failed = 0, passed = 0;
function eq(expr, expected) {
    let got;
    try { got = calc.format(calc.evaluate(expr)) } catch (e) { got = "ERR:" + e.message }
    if (got === expected) passed++;
    else { failed++; console.error(`FAIL ${expr} → ${got} (expected ${expected})`) }
}
function err(expr, msgPart) {
    try { calc.evaluate(expr); failed++; console.error(`FAIL ${expr} should throw`) }
    catch (e) { if (e.message.includes(msgPart)) passed++; else { failed++; console.error(`FAIL ${expr}: ${e.message}`) } }
}

eq("1+2*3", "7");
eq("(1+2)*3", "9");
eq("2^3^2", "512");
eq("-2^2", "-4");
eq("10/4", "2,5");
eq("2,5 × 2", "5");
eq("7 ÷ 2", "3,5");
eq("0.1+0.2", "0,3");
eq("50%", "0,5");
eq("200*15%", "30");
eq("5!", "120");
eq("√9", "3");
eq("sqrt(16)+1", "5");
eq("2π", "6,28318530718");
eq("3(4+1)", "15");
eq("ln(e)", "1");
eq("log(1000)", "3");
eq("1e3".replace("e3", "*10^3"), "1000");
eq("1/3", "0,333333333333");
eq("2^60", "1,1529215e+18");
calc.setDegrees(true); eq("sin(30)", "0,5"); calc.setDegrees(false);
eq("−3+5", "2");
eq("2e3", "2000");
eq("1,5e+18/1e18", "1,5");
eq("2e", "5,43656365692");
err("1/0", "Divisão por zero");
err("2+", "incompleta");
err("(1+2", "Esperado");
err("1,2,3", "Número inválido");
err("foo(2)", "desconhecida");
err("alert(1)", "desconhecida");
err("", "vazia");
err("(-1)!", "Fatorial");
err("sqrt(-1)", "indefinido");

console.log(`${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
