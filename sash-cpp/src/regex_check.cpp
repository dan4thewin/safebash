#include "sash/runtime.hpp"

#include <cstdio>
#include <iostream>

int main() {
    try {
        std::string pattern;
        char buffer[4096];
        while (const auto count = std::fread(buffer, 1, sizeof buffer, stdin)) {
            pattern.append(buffer, count);
            if (count < sizeof buffer) {
                break;
            }
        }
        if (!std::feof(stdin) || std::ferror(stdin)) {
            std::cerr << "regex validator: failed to read pattern\n";
            return 2;
        }
        static_cast<void>(sash::compile_regex(pattern));
        return 0;
    } catch (const sash::CommandError &error) {
        std::cerr << error.what() << '\n';
        return 1;
    } catch (const std::exception &error) {
        std::cerr << "regex validator: " << error.what() << '\n';
        return 2;
    }
}
