# Attendance engine

Present classes P and conducted classes H determine attendance P/H. Cancelled and unrecorded classes do not count. Excused sessions follow the configured policy.

For threshold T as a fraction, additional absences are floor(P/T − H), bounded at zero. Recovery requires ceil((T H − P)/(1 − T)) consecutive attended classes, bounded at zero. A missed class makes 100% recovery impossible. Zero conducted classes have no percentage. Remaining-class estimates require a schedule marked complete.

Subject, semester and session-type thresholds are stored in the policy. A subject override takes precedence over the general subject threshold. Eligibility and grade deductions are estimates.
