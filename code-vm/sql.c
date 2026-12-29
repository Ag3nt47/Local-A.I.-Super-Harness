// Standalone, in-memory SQLite with no file operations or extension loader.
// Each invocation gets a fresh instance. Statements that build tables in
// that private memory database may come first. The last statement must be
// read-only with one output column. JSON output is limited to 1 KiB.
#include "sqlite3.h"
#include <string.h>

static char source[4353];
char *buffer(void) { return source; }
static int deny_open(sqlite3_vfs *v, const char *s, sqlite3_file *f, int a, int *b) {
    return SQLITE_CANTOPEN;
}
static int no_files(sqlite3_vfs *v, const char *s, int flags, int *exists) {
    *exists = 0;
    return SQLITE_OK;
}
static int seed(sqlite3_vfs *v, int n, char *p) {
    memset(p, 42, n);
    return n;
}
static sqlite3_vfs vfs = {
    .iVersion = 1, .szOsFile = sizeof(sqlite3_file), .mxPathname = 256,
    .zName = "memory", .xOpen = deny_open, .xAccess = no_files, .xRandomness = seed,
};
int sqlite3_os_init(void) { return sqlite3_vfs_register(&vfs, 1); }
int sqlite3_os_end(void) { return SQLITE_OK; }

static int allow(void *u, int kind, const char *a, const char *b, const char *db, const char *trig) {
    switch (kind) {
    case SQLITE_SELECT:
    case SQLITE_RECURSIVE:
    case SQLITE_READ:
    // Writes reach only the private memory database of this instance.
    case SQLITE_CREATE_TABLE:
    case SQLITE_CREATE_INDEX:
    case SQLITE_CREATE_VIEW:
    case SQLITE_INSERT:
    case SQLITE_UPDATE:
    case SQLITE_DELETE:
        return SQLITE_OK;
    case SQLITE_FUNCTION: {
        static const char *names[] = {
            "count","sum","avg","min","max","total","abs","round","length","lower","upper",
            "row_number","lag","lead","first_value","last_value","nth_value","ntile","rank",
            "dense_rank","percent_rank","cume_dist","coalesce","nullif","ifnull","iif","typeof",
            "trim","substr","substring","replace","instr","like","glob","group_concat",NULL
        };
        for (int i=0; b && names[i]; i++)
            if (!sqlite3_stricmp(b,names[i])) return SQLITE_OK;
    }}
    return SQLITE_DENY;
}

int solve(int len, int mode) {
    if (len < 1 || len > 4352) return 0;
    source[len] = 0;
    sqlite3 *db = NULL;
    if (sqlite3_open_v2(":memory:", &db, SQLITE_OPEN_MEMORY | SQLITE_OPEN_READWRITE |
                        SQLITE_OPEN_CREATE | SQLITE_OPEN_PRIVATECACHE, "memory")) return 0;
    sqlite3_limit(db, SQLITE_LIMIT_LENGTH, 16384);
    sqlite3_limit(db, SQLITE_LIMIT_EXPR_DEPTH, 50);
    sqlite3_limit(db, SQLITE_LIMIT_COMPOUND_SELECT, 16);
    sqlite3_limit(db, SQLITE_LIMIT_VDBE_OP, 8192);
    sqlite3_limit(db, SQLITE_LIMIT_COLUMN, 64);
    sqlite3_limit(db, SQLITE_LIMIT_VARIABLE_NUMBER, 0);
    sqlite3_limit(db, SQLITE_LIMIT_ATTACHED, 0);
    if (sqlite3_set_authorizer(db, allow, NULL)) return 0;
    sqlite3_stmt *stmt = NULL;
    const char *next = source, *end = source+len;
    for (int count=0;; count++) {
        const char *tail = NULL;
        if (count > 32 || sqlite3_prepare_v2(db, next, (int)(end-next), &stmt, &tail) || !stmt)
            return 0;
        while (tail && tail < end && (*tail==' ' || *tail=='\n' || *tail=='\r' || *tail=='\t' || *tail==';'))
            tail++;
        if (!tail || tail >= end) break;
        // A statement before the last one only prepares data and returns nothing.
        if (sqlite3_stmt_readonly(stmt) || sqlite3_column_count(stmt)!=0) return 0;
        if (sqlite3_step(stmt)!=SQLITE_DONE || sqlite3_finalize(stmt)) return 0;
        stmt = NULL;
        next = tail;
    }
    if (!sqlite3_stmt_readonly(stmt) || sqlite3_column_count(stmt)!=1) return 0;
    static char result[1024];
    int n=0, rows=0, rc;
    result[n++]='[';
    while ((rc=sqlite3_step(stmt))==SQLITE_ROW) {
        if (++rows>128 || n>=1023) return 0;
        if (rows>1) result[n++]=',';
        int type=sqlite3_column_type(stmt,0);
        if (type==SQLITE_BLOB) return 0;
        const unsigned char *p=type==SQLITE_NULL ? (const unsigned char *)"null" :
                               sqlite3_column_text(stmt,0);
        if (!p) return 0;
        int bytes=type==SQLITE_NULL ? 4 : sqlite3_column_bytes(stmt,0);
        if (n+bytes+3>1024) return 0;
        if (type==SQLITE_TEXT) result[n++]='"';
        for (int i=0; i<bytes; i++) {
            if (p[i]<32 || n+4>1024) return 0;
            if (p[i]=='"' || p[i]=='\\') result[n++]='\\';
            result[n++]=p[i];
        }
        if (type==SQLITE_TEXT) result[n++]='"';
    }
    if (rc!=SQLITE_DONE || n>=1024) return 0;
    result[n++]=']';
    memcpy(source,result,n);
    return n;
}
