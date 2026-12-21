package org.neuzot.dial;

import java.security.SecureRandom;
import java.util.Objects;

// Owned by the controller thread. Check callback epochs there before applying results.
final class ControlPolicy {
    enum Mode { PC_ONLY, AUTO_SWITCH }
    enum Policy { AUTO, ASK, DENY }
    enum Decision { PASS, DROP, PROMPT, SEND }
    private enum Approval { NONE, GRANTED, REJECTED }
    private enum Availability { UNKNOWN, READY, FAILED }

    // Notifications can outlive the process, so a per-instance counter is unsafe.
    private static final SecureRandom RANDOM = new SecureRandom();
    private String profileId;
    private Mode mode = Mode.PC_ONLY;
    private Policy policy = Policy.DENY;
    private boolean enabled;
    private long visit, epoch, pending;
    private Approval approval = Approval.NONE;
    private Availability availability = Availability.UNKNOWN;

    void configure(String profileId, Mode mode, Policy policy) {
        this.mode = Objects.requireNonNull(mode);
        if (Objects.equals(this.profileId, profileId) && this.policy == policy) return;
        this.profileId = profileId;
        this.policy = Objects.requireNonNull(policy);
        invalidate(Approval.NONE);
    }

    void enable(boolean on) {
        if (enabled == on) return;
        enabled = on;
        invalidate(Approval.NONE);
    }

    void visit(long id) {
        if (visit == id) return;
        visit = id;
        // Leaving the LAN expires consent but does not undo a user refusal.
        invalidate(approval == Approval.REJECTED ? Approval.REJECTED : Approval.NONE);
    }

    private void invalidate(Approval next) {
        epoch++;
        pending = 0;
        approval = next;
        availability = Availability.UNKNOWN;
    }

    long epoch() { return epoch; }
    long pendingToken() { return pending; }

    void answer(long token, boolean allow) {
        if (token == 0 || token != pending) return;
        pending = 0;
        approval = allow ? Approval.GRANTED : Approval.REJECTED;
    }

    private boolean eligible() {
        return enabled && profileId != null && !profileId.isEmpty() && visit != 0
            && policy != Policy.DENY && approval != Approval.REJECTED;
    }

    boolean canProbe() {
        return eligible() && (policy == Policy.AUTO || approval == Approval.GRANTED);
    }

    void recovering() {
        availability = Availability.UNKNOWN;
    }

    // false means confirmed failure, not an outstanding authentication attempt.
    void availability(boolean ready) {
        if (canProbe()) availability = ready ? Availability.READY : Availability.FAILED;
    }

    Decision input() {
        if (!enabled) return Decision.PASS;
        Decision fallback = mode == Mode.AUTO_SWITCH ? Decision.PASS : Decision.DROP;
        if (!eligible()) return fallback;
        if (!canProbe()) {
            if (pending != 0) return Decision.DROP;
            do { pending = RANDOM.nextLong() & Long.MAX_VALUE; } while (pending == 0);
            return Decision.PROMPT;
        }
        if (availability == Availability.READY) return Decision.SEND;
        return availability == Availability.FAILED ? fallback : Decision.DROP;
    }
}
