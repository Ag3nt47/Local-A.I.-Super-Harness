// One request per instance. The host discards the entire memory after solve.
// Only the ECMAScript engine is linked, never quickjs-libc or its OS modules.
#include "quickjs.h"
#include <string.h>

static char source[4353];
char *buffer(void) { return source; }

static JSValue run(JSContext *ctx, const char *script) {
    return JS_Eval(ctx, script, strlen(script), "snippet.js", JS_EVAL_TYPE_GLOBAL);
}

static int rejections;
static void rejected(JSContext *ctx, JSValueConst promise, JSValueConst reason,
                     JS_BOOL handled, void *opaque) {
    rejections += handled ? -1 : 1;
}

int solve(int len, int mode) {
    if (len < 1 || len > 4352) return 0;
    source[len] = 0;
    JSRuntime *rt = JS_NewRuntime();
    if (!rt) return 0;
    JS_SetHostPromiseRejectionTracker(rt, rejected, NULL);
    JSContext *ctx = JS_NewContext(rt);
    if (!ctx) return 0;
    JSValue prelude = run(ctx,
        "const __sbLog=[];"
        "const console=Object.freeze({log:(...xs)=>{"
        " if(xs.some(x=>x!==null && (typeof x==='object'||typeof x==='function')))"
        " throw new Error('unsupported console argument');"
        " __sbLog.push(xs.map(String).join(' ')); }});"
        "const queueMicrotask=f=>{Promise.resolve().then(f)};"
        "delete globalThis.Date; delete Math.random;");
    if (JS_IsException(prelude)) return 0;
    JSValue result = run(ctx, source);
    if (JS_IsException(result)) return 0;
    for (int i = 0; JS_IsJobPending(rt); i++) {
        JSContext *job;
        if (i == 256 || JS_ExecutePendingJob(rt, &job) < 0) return 0;
    }
    if (rejections) return 0;
    if (mode == 0) {
        result = JS_JSONStringify(ctx, result, JS_UNDEFINED, JS_UNDEFINED);
    } else {
        result = run(ctx, mode == 1 ? "__sbLog.join('\\n')" : "__sbLog.join('')");
    }
    if (!JS_IsString(result)) return 0;
    size_t size;
    const char *text = JS_ToCStringLen(ctx, &size, result);
    if (!text || size > 1024) return 0;
    memcpy(source, text, size);
    return (int)size;
}
