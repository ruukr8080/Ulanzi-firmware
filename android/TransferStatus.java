package org.neuzot.dial;

// Main-thread counters for one authenticated session.
final class TransferStatus {
    private int received, succeeded, skipped, failed, unknown;
    private String result = "아직 전송한 동작 없음";

    String input(String signal, String slot, int action, boolean repeat) {
        String detail = slot == null ? "미등록" : slot;
        if (slot != null && action == 0) detail += " · 전송 안 함";
        else if (repeat && action > 2) detail += " · 반복 제외";
        return "입력 감지 " + (++received) + "건 · " + detail + " · " + signal;
    }

    void reply(String action, int code) {
        if (code == 1) {
            succeeded++;
            result = action + " · PC 실행 성공";
        } else if (code == 2) {
            result = action + " · 모의 실행";
        } else {
            failed++;
            result = action + " · PC 실행 실패";
        }
    }

    void uncertain() { unknown++; result="결과 미확인"; }

    void skip() { skipped++; }

    String summary() {
        return result + "\n전송 성공 누적 " + succeeded + "건"
            + " · 실패 "+failed+"건 · 미확인 "+unknown+"건"
            + (skipped == 0 ? "" : " · 지연으로 생략 " + skipped + "건");
    }

    static String error(Exception e) {
        return e instanceof SecurityException
            ? "PC 인증 실패 · 연결 키를 확인하거나 QR을 다시 스캔하세요."
            : "PC 연결 실패 · 주소, 같은 네트워크 여부와 수신기 실행 상태를 확인하세요.";
    }
}
