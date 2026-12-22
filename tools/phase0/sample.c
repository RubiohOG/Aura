#include <libproc.h>
#include <mach/mach_time.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <sys/resource.h>

// Read one process only. CPU percentage uses one core as 100%.
int main(int argc, char **argv) {
    if (argc != 3 && argc != 4) return 2;
    int pid = atoi(argv[1]), n = atoi(argv[2]);
    double period = argc == 4 ? atoi(argv[3]) / 1000.0 : 1.0;
    mach_timebase_info_data_t tb;
    mach_timebase_info(&tb);
    double tick = 1e-9 * tb.numer / tb.denom;
    struct rusage_info_v6 r, prev = {0};
    if (pid < 1 || n < 1 || period < 0.01) return 2;
    uint64_t start = mach_absolute_time(), last = start;
    printf("elapsed_s,footprint_MB,cpu_pct,energy_mJ,wakeups\n");
    for (int i = 0; i <= n; i++) {
        if (proc_pid_rusage(pid, RUSAGE_INFO_V6, (rusage_info_t *)&r)) {
            perror("proc_pid_rusage");
            return 1;
        }
        if (!r.ri_phys_footprint || (i && (prev.ri_proc_start_abstime != r.ri_proc_start_abstime ||
                                         r.ri_energy_nj < prev.ri_energy_nj))) {
            fprintf(stderr, "Process exited or counter reset.\n");
            return 1;
        }
        uint64_t now = mach_absolute_time();
        if (i) {
            double elapsed = (now - start) * tick;
            double cpu = (double)(r.ri_user_time + r.ri_system_time - prev.ri_user_time - prev.ri_system_time) / (now - last);
            printf("%.4f,%.3f,%.3f,%.6f,%llu\n",elapsed,r.ri_phys_footprint / 1e6,100*cpu,
                (r.ri_energy_nj - prev.ri_energy_nj) / 1e6, r.ri_interrupt_wkups - prev.ri_interrupt_wkups);
            fflush(stdout);
        }
        prev = r;
        last = now;
        if (i < n) mach_wait_until(start + (uint64_t)((i + 1) * period / tick));
    }
    return 0;
}
