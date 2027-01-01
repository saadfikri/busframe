/* lm server PORT | lm client PORT FILE: the same device and the same client, made with libmodbus, to compare. */
#include <errno.h>
#include <modbus.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int server(int port) {
    modbus_t *m = modbus_new_tcp("127.0.0.1", port);
    modbus_mapping_t *map = modbus_mapping_new(1008, 1008, 1008, 1008);
    for (int i = 0; i < 1008; i++) {
        map->tab_input_bits[i] = i * 7 % 3 == 0;
        map->tab_input_registers[i] = (uint16_t) (i * 40503u % 65536);
    }
    int s = modbus_tcp_listen(m, 5);
    if (s < 0) { perror("listen"); return 1; }
    puts("ready"); fflush(stdout);
    for (;;) {
        if (modbus_tcp_accept(m, &s) < 0) return 1;
        uint8_t query[MODBUS_TCP_MAX_ADU_LENGTH];
        int n;
        while ((n = modbus_receive(m, query)) >= 0)
            if (n > 0) modbus_reply(m, query, n, map);
        modbus_close(m);
    }
}

static void failed(void) {
    if (errno > MODBUS_ENOBASE && errno <= MODBUS_ENOBASE + 11) printf("exception %d\n", errno - MODBUS_ENOBASE);
    else printf("error %s\n", modbus_strerror(errno));
}

static int client(int port, const char *path) {
    static char line[1 << 16];
    modbus_t *m = modbus_new_tcp("127.0.0.1", port);
    FILE *f = fopen(path, "r");
    modbus_set_response_timeout(m, 20, 0);
    if (!f || modbus_connect(m) < 0) { perror("connect"); return 1; }
    while (fgets(line, sizeof line, f)) {
        int v[2000], n = 0;
        uint8_t bits[2000];
        uint16_t words[2000];
        char *kind = strtok(line, " \n"), *part;
        while ((part = strtok(NULL, " \n"))) v[n++] = atoi(part);
        modbus_set_slave(m, v[0]);
        for (int i = 2; i < n; i++) { bits[i - 2] = v[i] != 0; words[i - 2] = (uint16_t) v[i]; }
        int r;
        if (!strcmp(kind, "rc")) r = modbus_read_bits(m, v[1], v[2], bits);
        else if (!strcmp(kind, "rd")) r = modbus_read_input_bits(m, v[1], v[2], bits);
        else if (!strcmp(kind, "rh")) r = modbus_read_registers(m, v[1], v[2], words);
        else if (!strcmp(kind, "ri")) r = modbus_read_input_registers(m, v[1], v[2], words);
        else if (!strcmp(kind, "wc")) r = modbus_write_bit(m, v[1], v[2]);
        else if (!strcmp(kind, "wr")) r = modbus_write_register(m, v[1], (uint16_t) v[2]);
        else if (!strcmp(kind, "wcs")) r = modbus_write_bits(m, v[1], n - 2, bits);
        else r = modbus_write_registers(m, v[1], n - 2, words);
        if (r < 0) { failed(); continue; }
        if (kind[0] == 'w') { puts("ok"); continue; }
        if (kind[1] == 'c' || kind[1] == 'd') for (int i = 0; i < r; i++) putchar(bits[i] ? '1' : '0');
        else for (int i = 0; i < r; i++) printf(i ? " %d" : "%d", words[i]);
        putchar('\n');
    }
    modbus_close(m);
    return 0;
}

int main(int c, char **v) {
    return c > 2 && !strcmp(v[1], "server") ? server(atoi(v[2])) : c > 3 ? client(atoi(v[2]), v[3]) : 2;
}
