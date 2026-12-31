// One request per instance. The host discards the entire memory after solve.
// Only the ECMAScript engine is linked, never quickjs-libc or its OS modules.
//
// init does the work that no request can influence. The host may run it once
// and copy the memory it leaves into the new instance of every request.
#include "quickjs.h"
#include <string.h>

static char source[4353];
char *buffer(void) { return source; }

static JSContext *ctx;

static JSValue run(const char *script, size_t size) {
    return JS_Eval(ctx, script, size, "snippet.js", JS_EVAL_TYPE_GLOBAL);
}

static int rejections;
static void rejected(JSContext *ctx, JSValueConst promise, JSValueConst reason,
                     JS_BOOL handled, void *opaque) {
    rejections += handled ? -1 : 1;
}

#define PRELUDE \
    "const __sbLog=[];" \
    "const console=Object.freeze({log:(...xs)=>{" \
    " if(xs.some(x=>x!==null && (typeof x==='object'||typeof x==='function')))" \
    " throw new Error('unsupported console argument');" \
    " __sbLog.push(xs.map(String).join(' ')); }});" \
    "const queueMicrotask=f=>{Promise.resolve().then(f)};" \
    "delete globalThis.Date; delete Math.random;"

// Returns 1, or 0 if the engine could not be set up.
int init(void) {
    JSRuntime *rt = JS_NewRuntime();
    if (!rt) return 0;
    JS_SetHostPromiseRejectionTracker(rt, rejected, NULL);
    ctx = JS_NewContext(rt);
    return ctx && !JS_IsException(run(PRELUDE, sizeof PRELUDE - 1));
}

int solve(int len, int mode) {
    if (!ctx || len < 1 || len > 4352) return 0;
    source[len] = 0;
    JSRuntime *rt = JS_GetRuntime(ctx);
    JSValue result = run(source, len);
    if (JS_IsException(result)) return 0;
    for (int i = 0; JS_IsJobPending(rt); i++) {
        JSContext *job;
        if (i == 256 || JS_ExecutePendingJob(rt, &job) < 0) return 0;
    }
    if (rejections) return 0;
    if (mode == 0) {
        result = JS_JSONStringify(ctx, result, JS_UNDEFINED, JS_UNDEFINED);
    } else {
        const char *join = mode == 1 ? "__sbLog.join('\\n')" : "__sbLog.join('')";
        result = run(join, strlen(join));
    }
    if (!JS_IsString(result)) return 0;
    size_t size;
    const char *text = JS_ToCStringLen(ctx, &size, result);
    if (!text || size > 1024) return 0;
    memcpy(source, text, size);
    return (int)size;
}
