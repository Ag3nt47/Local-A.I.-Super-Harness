//! Run a program for an answer that has to be what the real runtime gives.
//! The guests are other implementations. They word their own errors in their
//! own way, compare text by character codes, and can miss the last digit of
//! a logarithm. An answer that rests on one of these is withheld.
use super::vm::{self, Language, Output, EXACT};

/// Functions of a C library, whose last digit differs between platforms.
const INEXACT: &str = "acosh|acos|asinh|asin|atan2|atanh|atan|cbrt|cosh|cos|degrees|dist|erfc|erf|expm1|exp2|exp|gamma|hypot|lgamma|log10|log1p|log2|log|pow|radians|sinh|sin|tanh|tan";

/// Added to a program that handles errors. An error the engine raised by
/// itself spoils the answer as soon as its wording is read, and so does the
/// guest's refusal to print an object.
const ERRORS: &str = r"let __sbBad=false;const __sbMade=new WeakSet;
const __sbSpoil=()=>{__sbBad=true;__sbLog.push('\u0001');return ''};
const __sbHide=(e,...ks)=>{for(const k of ks)Object.defineProperty(e,k,{configurable:true,get:__sbSpoil});return e};
const __sbSee=e=>e instanceof Error&&!__sbMade.has(e)?__sbHide(e,'message','stack'):e;
for(const k of ['Error','TypeError','RangeError','SyntaxError','ReferenceError','EvalError','URIError','AggregateError']){
const C=globalThis[k],own=(e,a)=>{if(a[0]==='unsupported console argument')__sbSpoil();__sbMade.add(e);return __sbHide(e,'stack')};
C.prototype.constructor=globalThis[k]=new Proxy(C,{construct:(t,a,n)=>own(Reflect.construct(t,a,n),a),apply:(t,m,a)=>own(Reflect.apply(t,m,a),a)});}
{const then=Promise.prototype.then;Promise.prototype.then=function(f,g){return then.call(this,f,typeof g==='function'?e=>g(__sbSee(e)):g)};}
";

/// Letters, digits and spaces in the order of the root collation, which is
/// the default. Any other text or an option stops the program.
const LOCALE: &str = r"String.prototype.localeCompare=function(b,l,o){const a=String(this);b=String(b);
if(o!==undefined||![undefined,'en','en-US'].includes(l)||/[^A-Za-z0-9 ]/.test(a+b)){__sbLog.push('\u0001');throw new Error('order');}
const x=a.toLowerCase(),y=b.toLowerCase();if(x!==y)return x<y?-1:1;
for(let i=0;i<a.length;i++)if(a[i]!==b[i])return a[i]===x[i]?-1:1;return 0;};
";

/// Whether an answer holds a number written with so many digits that its
/// last one shows how it was rounded. A result one or two digits short of
/// that may be the guest's alone.
fn long(answer: &str) -> bool {
    re!(r"\d[\d.]*").find_iter(answer).any(|n| {
        let digits = n.as_str().trim_start_matches(['0', '.']);
        digits.bytes().filter(u8::is_ascii_digit).count() >= 14
    })
}

/// Rewrite `a ** b` between plain names and numbers as a call that can be
/// nudged.
fn powers(code: &str) -> String {
    re!(r"(^|[^\w.)\]$])([A-Za-z_]\w*|\d+(?:\.\d+)?)\s*\*\*\s*([A-Za-z_]\w*|\d+(?:\.\d+)?)($|[^\w.(\[*\s]|\s+[^*\s]|\s*\n)")
        .replace_all(code, "${1}__sbPow($2, $3)$4")
        .into_owned()
}

/// Run a program as it is and with the results of its inexact functions
/// moved a little up and down. It has one answer where all three agree.
fn agreed(lang: Language, sources: [String; 3], mode: i32) -> Option<String> {
    let jobs = sources.map(|source| (lang, source, mode));
    let mut answers = vm::together(&jobs)?.into_iter();
    let first = answers.next()??;
    answers
        .all(|other| other.as_deref() == Some(first.as_str()))
        .then_some(first)
}

/// The nudged forms of a JavaScript program. `None` when it calls nothing
/// inexact.
fn nudged_js(code: &str) -> Option<[String; 2]> {
    let powered = powers(code);
    let calls = form(r"\bMath\b", code) && form(&format!(r"\b(?:{INEXACT})\b"), code);
    if !calls && powered == code {
        return None;
    }
    let names = INEXACT.replace('|', "','");
    Some(["1.00000000000001", "0.99999999999999"].map(|k| {
        format!("const __sbNear=r=>typeof r!=='number'||String(r).length<14?r:r*{k},__sbPow=(a,b)=>__sbNear(a**b);\nfor(const k of ['{names}']){{const f=Math[k];if(f)Math[k]=(...a)=>__sbNear(f(...a));}}\n{powered}")
    }))
}

fn form(pattern: &str, text: &str) -> bool {
    crate::harness::pattern::Regex::new(pattern).is_ok_and(|p| p.is_match(text))
}

/// A JavaScript program with the guards it needs, or `None` when it uses
/// something the guest does in its own way. The flag tells that reading an
/// engine's message spoils the result.
pub(super) fn guarded(code: &str) -> Option<(String, bool)> {
    if re!(r"\btoLocale(?:Date|Time)?String\b|\bCollator\b|\b(?:capture|prepare)StackTrace\b")
        .is_match(code)
    {
        return None;
    }
    let mut source = code.to_owned();
    let handles = re!(r"\bcatch\b|\ballSettled\b|\.\s*then\s*\([\s\S]*,").is_match(code);
    if handles {
        let handler = re!(r"\}(\s*)catch\s*\(\s*([^()]*?)\s*\)\s*\{");
        let named = re!(r"(?:^|[^.\w\s])\s*catch\s*\(").find_iter(code).count();
        if handler.find_iter(code).count() != named {
            return None;
        }
        source = handler
            .replace_all(code, |c: &regex::Captures| {
                format!(
                    "}}{}catch(__sbE){{__sbSee(__sbE);let {}=__sbE;",
                    &c[1], &c[2]
                )
            })
            .into_owned();
        source.insert_str(0, ERRORS);
    }
    if code.contains("localeCompare") {
        source.insert_str(0, LOCALE);
    }
    Some((source, handles))
}

/// What a JavaScript program writes to the console, or the value of its
/// last expression as JSON.
pub(super) fn javascript(code: &str, mode: i32) -> Option<String> {
    let run = |code: &str| -> Option<String> {
        let (source, handles) = guarded(code)?;
        if mode != 0 || !handles {
            return Some(source);
        }
        // The value is written out after all jobs have run, so a message
        // that was read by then still spoils it.
        let (before, last) = super::locate::closing(&source, true)?;
        let last = last.trim().trim_end_matches(';').trim_start_matches(';');
        Some(format!("{before}\n;(v=>({{toJSON:()=>__sbBad?'\\u0001':v&&typeof v.toJSON==='function'?v.toJSON():v}}))({last})"))
    };
    let answer = match nudged_js(code) {
        Some([up, down]) => agreed(
            Language::JavaScript,
            [run(code)?, run(&up)?, run(&down)?],
            mode,
        )?,
        None => vm::javascript(&run(code)?, mode)?,
    };
    let inexact = code.contains("**") && long(&answer);
    (!inexact && !answer.contains("\\u0001")).then_some(answer)
}

/// Whether a Python program can only hold whole numbers and raises them to
/// written-out powers. Such powers are exact, and two more runs for nothing
/// would cost a long program its answer.
fn whole_powers(code: &str) -> bool {
    !re!(r"\d\.|\.\d|\d[eEjJ]|(?:^|[^/])/(?:[^/]|$)|\b(?:float|complex|truediv|pow|math|cmath|statistics|random|time|decimal|fractions|eval|exec|import_module|__import__|__truediv__|__pow__)\b")
        .is_match(code)
        && re!(r"\*\*").find_iter(code).all(|m| {
            re!(r"^\s*\d+(?:$|[^\w.(\[*\s]|\s+[^*\s]|\s*\n)").is_match(&code[m.end()..])
        })
}

/// The nudged forms of a Python program. `Ok(None)` when it calls nothing
/// inexact, `Err` when the calls cannot be told apart.
fn nudged_python(code: &str) -> Result<Option<[String; 2]>, ()> {
    if whole_powers(code) {
        return Ok(None);
    }
    let mut source = powers(code);
    let mut names = std::collections::BTreeSet::new();
    if source != code {
        names.insert("pow".to_owned());
    }
    let inexact = |name: &str| INEXACT.split('|').any(|n| n == name);
    for line in code
        .lines()
        .filter(|l| re!(r"\bimport\b.*\bmath\b|\bmath\b.*\bimport\b").is_match(l))
    {
        let whole = re!(
            r"^import\s+(?:[\w.]+\s*,\s*)*math(?:\s+as\s+(\w+))?(?:\s*,\s*[\w.]+)*\s*(?:#.*)?$"
        );
        if let Some(c) = whole.captures(line) {
            let alias = c.get(1).map_or("math", |m| m.as_str());
            let call =
                crate::harness::pattern::Regex::new(&format!(r"\b{alias}\s*\.\s*({INEXACT})\b"))
                    .map_err(|_| ())?;
            names.extend(call.captures_iter(&source).map(|c| c[1].to_owned()));
            source = call.replace_all(&source, "__sb_$1").into_owned();
        } else if let Some(c) =
            re!(r"^from\s+math\s+import\s+([\w\s,]+?)\s*(?:#.*)?$").captures(line)
        {
            let mut bound = String::from(line);
            for item in c[1].split(',').map(str::trim) {
                let (name, alias) = item.split_once(" as ").unwrap_or((item, item));
                let (name, alias) = (name.trim(), alias.trim());
                if inexact(name) {
                    names.insert(name.to_owned());
                    bound.push_str(&format!("\n{alias} = __sb_{name}"));
                }
            }
            source = source.replacen(line, &bound, 1);
        } else if form(&format!(r"\b(?:{INEXACT})\b|\*"), code) {
            // An import inside a function, or of everything.
            return Err(());
        }
    }
    // The built-in `pow` with a fraction is the operator by another name.
    let pow = re!(r"(^|[^.\w])pow\(");
    if pow.is_match(code)
        && !names.contains("pow")
        && !code.contains("def pow")
        && !code.contains("import pow")
    {
        names.insert("pow".to_owned());
        source = pow.replace_all(&source, "${1}__sbPow3(").into_owned();
    }
    if names.is_empty() {
        return Ok(None);
    }
    Ok(Some(["1.00000000000001", "0.99999999999999"].map(|k| {
        // A logarithm to a base is a quotient of two, so not even a whole
        // result is certain.
        let mut head = format!("import math as __sb_math\ndef __sb_near(r, sure=True):\n    return r if not isinstance(r, float) or sure and len(str(r)) < 14 else r * {k}\ndef __sbPow(a, b):\n    return __sb_near(a ** b)\ndef __sbPow3(a, b, c=None):\n    return __sb_near(a ** b) if c is None else pow(a, b, c)\n");
        for name in &names {
            head.push_str(&if name == "log" {
                "def __sb_log(x, b=None):\n    return __sb_near(__sb_math.log(x)) if b is None else __sb_near(__sb_math.log(x, b), False)\n".to_owned()
            } else {
                format!("def __sb_{name}(*a):\n    return __sb_near(__sb_math.{name}(*a))\n")
            });
        }
        head + &source
    })))
}

/// The output or value of a Python program, as CPython would give it.
pub(crate) fn python(code: &str, mode: Output) -> Option<String> {
    let answer = match nudged_python(code).ok()? {
        Some([up, down]) => agreed(
            Language::Python,
            [code.to_owned(), up, down],
            mode as i32 | EXACT,
        )
        .filter(|answer| !answer.contains(" at 0x"))?,
        None => vm::exact(code, mode)?,
    };
    // A function reached in a way the nudges do not see.
    let hidden = re!(
        r"\b(?:statistics|cmath)\b|[(,=\[]\s*math\s*[,)\]\n]|\bmath\s*\.\s*__|\bmath\b.*\*\s*$"
    )
    .is_match(code);
    let inexact = (hidden || code.contains("**") || code.contains("pow(")) && fraction(&answer);
    (!inexact).then_some(answer)
}

/// Whether an answer holds a fraction with all its digits.
fn fraction(answer: &str) -> bool {
    re!(r"\d+\.\d+").find_iter(answer).any(|n| long(n.as_str()))
}
