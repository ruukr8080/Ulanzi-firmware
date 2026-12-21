package org.neuzot.dial;

final class Startup {
    static String stopWarning(boolean saved) {
        return saved ? null : "자동 재개 해제 저장 실패 · 접근성 설정에서 다이얼 제어를 꺼 주세요.";
    }

    static boolean shouldResume(boolean dedicated,boolean enabled,boolean unlocked,boolean permitted) {
        return dedicated && enabled && unlocked && permitted;
    }
}
