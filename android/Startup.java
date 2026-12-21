package org.neuzot.dial;

final class Startup {
    static String enable(boolean previous,java.util.function.Predicate<Boolean> commit) {
        if (commit.test(true)) return null;
        // SharedPreferences changes memory before reporting disk failure.
        commit.test(previous);
        return "제어 시작 설정을 저장하지 못했습니다. 저장소를 확인하세요.";
    }

    static String stopWarning(boolean saved) {
        return saved ? null : "자동 재개 해제 저장 실패 · 접근성 설정에서 다이얼 제어를 꺼 주세요.";
    }

    static boolean shouldResume(boolean dedicated,boolean enabled,boolean unlocked,boolean permitted) {
        return dedicated && enabled && unlocked && permitted;
    }
}
