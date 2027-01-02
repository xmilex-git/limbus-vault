// Java와 Blood 사이. 화면의 RGBA를 BGRA로 바꾸고, 글자 읽기는 거꾸로 Java에 시킨다.
#include <stddef.h>
#include <stdint.h>

#ifndef __ANDROID__
// PC에서 타입 검사와 시험을 할 때만 쓰는 빈 것.
int32_t phone_read(const uint8_t *p, size_t n, uint32_t w, uint32_t h, uint8_t *out, size_t cap) {
    (void)p; (void)n; (void)w; (void)h; (void)out; (void)cap;
    return 0;
}
int32_t phone_attach(uint64_t vm) { (void)vm; return 0; }
#else
#include <jni.h>
#include <stdlib.h>
#include <string.h>

uint64_t phone_open(const uint8_t *, size_t, const uint8_t *, size_t, const uint8_t *, size_t,
                    const uint8_t *, size_t, const uint8_t *, size_t, const uint8_t *, size_t);
void phone_close(uint64_t);
int32_t phone_look(uint64_t, const uint8_t *, size_t, uint32_t, uint32_t, uint64_t, uint32_t *);
void phone_rest(uint64_t);
void phone_act(uint64_t, int32_t, int32_t);
int32_t phone_marks(uint64_t, uint32_t, uint32_t, uint8_t *, size_t);
int32_t phone_board(uint64_t, uint8_t *, size_t);
int32_t phone_saved(uint64_t, uint8_t *, size_t);
int32_t phone_gifts(uint64_t, uint8_t *, size_t);
int32_t phone_heard(uint64_t, uint8_t *, size_t);

// 부르는 동안만 쓴다. 모두 읽는 스레드 하나에서만 부른다.
static JNIEnv *env_now;
static jclass engine;
static jmethodID read_text;

#define J(name) java_##name

static void swap(uint8_t *to, const uint8_t *from, size_t points) {
    for (size_t i = 0; i < points; i++) {
        uint32_t c;
        memcpy(&c, from + i * 4, 4);
        c = (c & 0xff00ff00u) | ((c & 0xff) << 16) | ((c >> 16) & 0xff);
        memcpy(to + i * 4, &c, 4);
    }
}

int32_t phone_read(const uint8_t *p, size_t n, uint32_t w, uint32_t h, uint8_t *out, size_t cap) {
    JNIEnv *e = env_now;
    if (!e || n != (size_t)w * h * 4) return 0;
    uint8_t *rgba = malloc(n);
    if (!rgba) return 0;
    swap(rgba, p, n / 4);
    int32_t got = 0;
    jobject buffer = (*e)->NewDirectByteBuffer(e, rgba, (jlong)n);
    jbyteArray text = buffer ? (*e)->CallStaticObjectMethod(e, engine, read_text, buffer, (jint)w, (jint)h) : NULL;
    if ((*e)->ExceptionCheck(e)) {
        (*e)->ExceptionClear(e);
        text = NULL;
    }
    if (text) {
        jsize len = (*e)->GetArrayLength(e, text);
        if ((size_t)len <= cap) {
            (*e)->GetByteArrayRegion(e, text, 0, len, (jbyte *)out);
            got = len;
        }
        (*e)->DeleteLocalRef(e, text);
    }
    if (buffer) (*e)->DeleteLocalRef(e, buffer);
    free(rgba);
    return got;
}

static jlong J(open)(JNIEnv *e, jclass c, jobjectArray parts) {
    (void)c;
    jbyteArray a[6];
    jbyte *p[6];
    jsize n[6];
    for (int i = 0; i < 6; i++) {
        a[i] = (*e)->GetObjectArrayElement(e, parts, i);
        n[i] = (*e)->GetArrayLength(e, a[i]);
        p[i] = (*e)->GetByteArrayElements(e, a[i], NULL);
    }
#define P(i) (const uint8_t *)p[i], (size_t)n[i]
    uint64_t h = phone_open(P(0), P(1), P(2), P(3), P(4), P(5));
    for (int i = 0; i < 6; i++) (*e)->ReleaseByteArrayElements(e, a[i], p[i], JNI_ABORT);
    return (jlong)h;
}

static void J(close)(JNIEnv *e, jclass c, jlong h) { (void)e; (void)c; phone_close((uint64_t)h); }
static void J(rest)(JNIEnv *e, jclass c, jlong h) { (void)e; (void)c; phone_rest((uint64_t)h); }
static void J(act)(JNIEnv *e, jclass c, jlong h, jint what, jint n) { (void)e; (void)c; phone_act((uint64_t)h, what, n); }

// 아래 4바이트는 쉴 시간, 그 위 1비트는 바뀌었는지. `x`부터 `w`만큼만 본다.
static jlong J(look)(JNIEnv *e, jclass c, jlong h, jobject pixels, jint stride, jint x, jint w, jint height, jlong now) {
    (void)c;
    const uint8_t *from = (*e)->GetDirectBufferAddress(e, pixels);
    size_t n = (size_t)w * height * 4;
    uint8_t *bgra = from ? malloc(n) : NULL;
    if (!bgra) return 400;
    for (jint y = 0; y < height; y++) swap(bgra + (size_t)y * w * 4, from + (size_t)y * stride + (size_t)x * 4, (size_t)w);
    uint32_t next = 400;
    env_now = e;
    int32_t changed = phone_look((uint64_t)h, bgra, n, (uint32_t)w, (uint32_t)height, (uint64_t)now, &next);
    env_now = NULL;
    free(bgra);
    return (jlong)next | ((jlong)(changed != 0) << 32);
}

static uint8_t text_out[1 << 18];
static jbyteArray bytes(JNIEnv *e, int32_t n) {
    if (n < 0) n = 0;
    jbyteArray a = (*e)->NewByteArray(e, n);
    if (a) (*e)->SetByteArrayRegion(e, a, 0, n, (const jbyte *)text_out);
    return a;
}
static jbyteArray J(marks)(JNIEnv *e, jclass c, jlong h, jint w, jint height) {
    (void)c;
    return bytes(e, phone_marks((uint64_t)h, (uint32_t)w, (uint32_t)height, text_out, sizeof text_out));
}
static jbyteArray J(board)(JNIEnv *e, jclass c, jlong h) { (void)c; return bytes(e, phone_board((uint64_t)h, text_out, sizeof text_out)); }
static jbyteArray J(saved)(JNIEnv *e, jclass c, jlong h) { (void)c; return bytes(e, phone_saved((uint64_t)h, text_out, sizeof text_out)); }
static jbyteArray J(gifts)(JNIEnv *e, jclass c, jlong h) { (void)c; return bytes(e, phone_gifts((uint64_t)h, text_out, sizeof text_out)); }
static jbyteArray J(heard)(JNIEnv *e, jclass c, jlong h) { (void)c; return bytes(e, phone_heard((uint64_t)h, text_out, sizeof text_out)); }

// 밖으로 보이는 것은 Blood의 함수뿐이라 Java가 이름으로 못 찾는다. 켤 때 하나씩 알려 준다.
int32_t phone_attach(uint64_t raw) {
    JavaVM *vm = (JavaVM *)(uintptr_t)raw;
    JNIEnv *e;
    if ((*vm)->GetEnv(vm, (void **)&e, JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
    jclass c = (*e)->FindClass(e, "io/github/xmilexgit/mephistopheles/Engine");
    if (!c) return JNI_ERR;
    engine = (*e)->NewGlobalRef(e, c);
    read_text = (*e)->GetStaticMethodID(e, c, "read", "(Ljava/nio/ByteBuffer;II)[B");
    const JNINativeMethod all[] = {
        {"open", "([[B)J", (void *)java_open},
        {"close", "(J)V", (void *)java_close},
        {"look", "(JLjava/nio/ByteBuffer;IIIIJ)J", (void *)java_look},
        {"rest", "(J)V", (void *)java_rest},
        {"act", "(JII)V", (void *)java_act},
        {"marks", "(JII)[B", (void *)java_marks},
        {"board", "(J)[B", (void *)java_board},
        {"saved", "(J)[B", (void *)java_saved},
        {"gifts", "(J)[B", (void *)java_gifts},
        {"heard", "(J)[B", (void *)java_heard},
    };
    if (!read_text || (*e)->RegisterNatives(e, c, all, sizeof all / sizeof *all) != JNI_OK) return JNI_ERR;
    return JNI_VERSION_1_6;
}
#endif
