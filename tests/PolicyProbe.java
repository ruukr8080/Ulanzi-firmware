package org.neuzot.dial;

import org.neuzot.dial.ControlPolicy.*;
import static org.neuzot.dial.ControlPolicy.Decision.*;

final class PolicyProbe {
    private static ControlPolicy start(Mode mode, Policy policy) {
        ControlPolicy p = new ControlPolicy();
        p.configure("pc", mode, policy);
        assert p.input() == PASS && !p.canProbe();
        p.enable(true);
        p.visit(1);
        return p;
    }

    private static int count(Decision... targets) {
        ControlPolicy p = start(Mode.AUTO_SWITCH, Policy.ASK);
        int hits = 0;
        for (int i = 0; i < 10; i++) {
            Decision decision = p.input();
            for (Decision target : targets) if (decision == target) hits++;
            assert !p.canProbe();
        }
        return hits;
    }

    private static int promptsForTenTurns() { return count(PROMPT); }
    private static int actionsBeforeApproval() { return count(SEND, PASS); }

    private static boolean staleApprovalCanSend() {
        for (int change = 0; change < 5; change++) {
            ControlPolicy p = start(Mode.PC_ONLY, Policy.ASK);
            assert p.input() == PROMPT;
            long stale = p.pendingToken(), epoch = p.epoch();
            switch (change) {
                case 0: p.configure("other", Mode.PC_ONLY, Policy.ASK); break;
                case 1: p.visit(0); p.visit(2); break;
                case 2: p.enable(false); p.enable(true); break;
                case 3:
                    p.configure("pc", Mode.PC_ONLY, Policy.AUTO);
                    p.configure("pc", Mode.PC_ONLY, Policy.ASK);
                    break;
                case 4: p = start(Mode.PC_ONLY, Policy.ASK); break;
            }
            assert change == 4 || epoch != p.epoch();
            assert p.pendingToken() == 0 && p.input() == PROMPT;
            long current = p.pendingToken();
            assert current != 0 && current != stale;
            p.answer(stale, true);
            p.availability(true);
            if (p.canProbe() || p.input() != DROP) return true;
            assert p.pendingToken() == current;
            p.answer(current, true);
            assert p.pendingToken() == 0 && p.input() == DROP;
        }
        return false;
    }

    public static void main(String[] args) {
        assert promptsForTenTurns() == 1;
        assert actionsBeforeApproval() == 0;
        assert !staleApprovalCanSend();
        for (Mode mode : Mode.values()) {
            Decision fallback = mode == Mode.PC_ONLY ? DROP : PASS;
            ControlPolicy denied = start(mode, Policy.DENY);
            denied.availability(true);
            assert denied.input() == fallback && !denied.canProbe();

            ControlPolicy rejected = start(mode, Policy.ASK);
            assert rejected.input() == PROMPT;
            long token = rejected.pendingToken();
            rejected.answer(token, false);
            rejected.answer(token, true);
            assert rejected.input() == fallback && !rejected.canProbe();
            rejected.visit(2);
            assert rejected.input() == fallback;
            rejected.enable(false);
            assert rejected.input() == PASS;
            rejected.enable(true);
            assert rejected.input() == PROMPT;

            for (Policy policy : new Policy[]{Policy.AUTO, Policy.ASK}) {
                ControlPolicy p = start(mode, policy);
                if (policy == Policy.ASK) {
                    assert p.input() == PROMPT;
                    p.answer(p.pendingToken(), true);
                }
                assert p.canProbe() && p.input() == DROP;
                p.availability(true);
                long epoch = p.epoch();
                p.configure("pc", mode, policy);
                p.enable(true);
                p.visit(1);
                assert p.epoch() == epoch && p.input() == SEND;
                p.recovering();
                assert p.input() == DROP;
                p.availability(false);
                assert p.input() == fallback && p.canProbe();
                p.availability(true);
                assert p.input() == SEND;
                p.visit(0);
                assert !p.canProbe() && p.input() == fallback;
                p.visit(2);
                assert p.input() == (policy == Policy.ASK ? PROMPT : DROP);
            }
        }
        System.out.println("PolicyProbe passed");
    }
}
